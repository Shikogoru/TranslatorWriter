Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
$failures = New-Object System.Collections.Generic.List[string]

function Add-Failure {
    param([string]$Message)
    $script:failures.Add($Message) | Out-Null
}

function Get-RelativePath {
    param([string]$FullPath)
    $prefix = $script:repoRoot.TrimEnd('\', '/') + [System.IO.Path]::DirectorySeparatorChar
    if ($FullPath.StartsWith($prefix, [System.StringComparison]::OrdinalIgnoreCase)) {
        return $FullPath.Substring($prefix.Length)
    }
    return $FullPath
}

function Strip-TomlComment {
    param([string]$Line)
    $inDouble = $false
    $inSingle = $false
    $escaped = $false
    for ($i = 0; $i -lt $Line.Length; $i++) {
        $ch = $Line[$i]
        if ($escaped) {
            $escaped = $false
            continue
        }
        if ($inDouble -and $ch -eq '\') {
            $escaped = $true
            continue
        }
        if (-not $inSingle -and $ch -eq '"') {
            $inDouble = -not $inDouble
            continue
        }
        if (-not $inDouble -and $ch -eq "'") {
            $inSingle = -not $inSingle
            continue
        }
        if (-not $inDouble -and -not $inSingle -and $ch -eq '#') {
            return $Line.Substring(0, $i)
        }
    }
    return $Line
}

function Test-PatternInFiles {
    param(
        [string]$Directory,
        [array]$Rules,
        [bool]$CaseSensitive = $true
    )
    if (-not (Test-Path -LiteralPath $Directory)) {
        return
    }
    $files = @(Get-ChildItem -LiteralPath $Directory -Recurse -File -Filter '*.rs')
    foreach ($file in $files) {
        $rel = Get-RelativePath -FullPath $file.FullName
        $lines = Get-Content -LiteralPath $file.FullName -Encoding UTF8
        if ($null -eq $lines) {
            continue
        }
        $lineNo = 0
        foreach ($line in @($lines)) {
            $lineNo++
            foreach ($rule in $Rules) {
                $matched = if ($CaseSensitive) {
                    $line -cmatch $rule.Pattern
                } else {
                    $line -match $rule.Pattern
                }
                if ($matched) {
                    Add-Failure "${rel}:${lineNo}: forbidden pattern '$($rule.Name)'"
                }
            }
        }
    }
}

$workspacePackages = @('tw-core', 'tw-provider', 'tw-ui-win', 'tw-global', 'tw-app')
$allowedDepsByCrate = @{
    'tw-core'     = @()
    'tw-provider' = @('tw-core')
    'tw-ui-win'   = @('tw-core')
    'tw-global'   = @('tw-core', 'tw-provider', 'tw-ui-win')
    'tw-app'      = @('tw-core', 'tw-provider', 'tw-ui-win', 'tw-global')
}

$cratesDir = Join-Path $repoRoot 'crates'
$crateManifests = if (Test-Path -LiteralPath $cratesDir) {
    @(Get-ChildItem -LiteralPath $cratesDir -Directory | ForEach-Object {
        $manifest = Join-Path $_.FullName 'Cargo.toml'
        if (Test-Path -LiteralPath $manifest) {
            Get-Item -LiteralPath $manifest
        }
    })
} else {
    @()
}

if ($crateManifests.Count -eq 0) {
    Add-Failure 'crates/: no crate Cargo.toml manifests found'
}

foreach ($manifest in $crateManifests) {
    $crateName = $manifest.Directory.Name
    $rel = Get-RelativePath -FullPath $manifest.FullName
    if ($allowedDepsByCrate.ContainsKey($crateName)) {
        $allowed = @($allowedDepsByCrate[$crateName])
    } else {
        Add-Failure "${rel}: unknown crate '$crateName' not declared in allowedDepsByCrate"
        $allowed = @()
    }
    $lines = Get-Content -LiteralPath $manifest.FullName -Encoding UTF8
    $inDepSection = $false
    $subDepName = $null
    $subDepHasPath = $false
    $lineNo = 0

    foreach ($rawLine in @($lines)) {
        $lineNo++
        if ($null -eq $rawLine) {
            continue
        }
        $trimmed = (Strip-TomlComment -Line $rawLine).Trim()
        if ($trimmed.Length -eq 0) {
            continue
        }

        if ($trimmed -cmatch '^\[(.+)\]$') {
            if ($null -ne $subDepName -and -not $subDepHasPath) {
                Add-Failure "${rel}: dependency table '$subDepName' missing path ="
            }
            $inDepSection = $false
            $subDepName = $null
            $subDepHasPath = $false
            $header = $Matches[1].Trim()
            if ($header -cmatch '^(?:target\..+\.)?(?:dev-|build-)?dependencies$') {
                $inDepSection = $true
            } elseif ($header -cmatch '^(?:target\..+\.)?(?:dev-|build-)?dependencies\.([A-Za-z0-9_-]+)$') {
                $depName = $Matches[1]
                if ($crateName -eq 'tw-core') {
                    Add-Failure "${rel}:${lineNo}: tw-core must have zero dependencies (found '$depName')"
                } elseif ($allowed -notcontains $depName) {
                    Add-Failure "${rel}:${lineNo}: disallowed dependency '$depName'"
                } else {
                    $subDepName = $depName
                    $subDepHasPath = $false
                }
            }
            continue
        }

        if ($null -ne $subDepName) {
            if ($trimmed -cmatch '^path\s*=\s*"[^"]+"$') {
                $subDepHasPath = $true
            } elseif ($trimmed -cmatch '^(version|git|registry|workspace)\s*=') {
                Add-Failure "${rel}:${lineNo}: dependency '$subDepName' must only reference local path"
            }
            continue
        }

        if ($inDepSection) {
            if ($crateName -eq 'tw-core') {
                Add-Failure "${rel}:${lineNo}: tw-core must have zero dependencies ($trimmed)"
            } elseif ($trimmed -cmatch '^([A-Za-z0-9_-]+)\s*=\s*(.+)$') {
                $depName = $Matches[1]
                $depVal = $Matches[2].Trim()
                if ($allowed -notcontains $depName) {
                    Add-Failure "${rel}:${lineNo}: disallowed dependency '$depName'"
                } elseif ($depVal -notmatch 'path\s*=\s*"[^"]+"' -or $depVal -match '\b(version|git|registry|workspace)\s*=') {
                    Add-Failure "${rel}:${lineNo}: dependency '$depName' must use only path ="
                }
            } else {
                Add-Failure "${rel}:${lineNo}: unrecognized dependency entry '$trimmed'"
            }
        }
    }

    if ($null -ne $subDepName -and -not $subDepHasPath) {
        Add-Failure "${rel}: dependency table '$subDepName' missing path ="
    }
}

$rootManifest = Join-Path $repoRoot 'Cargo.toml'
if (Test-Path -LiteralPath $rootManifest) {
    $rootLines = Get-Content -LiteralPath $rootManifest -Encoding UTF8
    $inRootDep = $false
    $lineNo = 0
    foreach ($rawLine in @($rootLines)) {
        $lineNo++
        if ($null -eq $rawLine) {
            continue
        }
        $trimmed = (Strip-TomlComment -Line $rawLine).Trim()
        if ($trimmed.Length -eq 0) {
            continue
        }
        if ($trimmed -cmatch '^\[(.+)\]$') {
            $header = $Matches[1].Trim()
            $inRootDep = $header -cmatch '^(?:workspace\.|target\..+\.)?(?:dev-|build-)?dependencies(?:\.|$)'
            continue
        }
        if ($inRootDep) {
            Add-Failure "Cargo.toml:${lineNo}: root manifest must not declare dependencies ($trimmed)"
        }
    }
}

$cargoLock = Join-Path $repoRoot 'Cargo.lock'
if (Test-Path -LiteralPath $cargoLock) {
    $lockLines = Get-Content -LiteralPath $cargoLock -Encoding UTF8
    $inPackage = $false
    $lineNo = 0
    foreach ($rawLine in @($lockLines)) {
        $lineNo++
        if ($null -eq $rawLine) {
            continue
        }
        if ($rawLine -cmatch '^\s*source\s*=') {
            Add-Failure "Cargo.lock:${lineNo}: external source line is forbidden"
        }
        $trimmed = $rawLine.Trim()
        if ($trimmed -ceq '[[package]]') {
            $inPackage = $true
            continue
        }
        if ($trimmed -cmatch '^\[') {
            $inPackage = $false
            continue
        }
        if ($inPackage -and $trimmed -cmatch '^name\s*=\s*"([^"]+)"$') {
            $pkgName = $Matches[1]
            if ($workspacePackages -notcontains $pkgName) {
                Add-Failure "Cargo.lock:${lineNo}: non-workspace package '$pkgName'"
            }
        }
    }
}

$coreForbidden = @(
    @{ Name = 'use windows';     Pattern = '\buse\s+windows\b' },
    @{ Name = 'use ureq';        Pattern = '\buse\s+ureq\b' },
    @{ Name = 'std::fs';         Pattern = '\bstd::fs\b' },
    @{ Name = 'std::net';        Pattern = '\bstd::net\b' },
    @{ Name = 'std::thread';     Pattern = '\bstd::thread\b' },
    @{ Name = 'Instant::now';    Pattern = '\bInstant::now\b' },
    @{ Name = 'SystemTime::now'; Pattern = '\bSystemTime::now\b' },
    @{ Name = 'extern "system"'; Pattern = '\bextern\s+"system"' },
    @{ Name = 'unsafe';          Pattern = '\bunsafe\b' },
    @{ Name = 'println!';        Pattern = '\bprintln!' },
    @{ Name = 'dbg!';            Pattern = '\bdbg!' }
)
Test-PatternInFiles -Directory (Join-Path $repoRoot 'crates\tw-core\src') -Rules $coreForbidden -CaseSensitive $true

$providerForbidden = @(
    @{ Name = 'user32'; Pattern = '\buser32\b' },
    @{ Name = 'gdi32';  Pattern = '\bgdi32\b' }
)
Test-PatternInFiles -Directory (Join-Path $repoRoot 'crates\tw-provider\src') -Rules $providerForbidden -CaseSensitive $false

$forbiddenExts = @('.js', '.ts', '.html', '.css')
$allFiles = @(Get-ChildItem -LiteralPath $repoRoot -Recurse -File -Force)
foreach ($file in $allFiles) {
    $rel = Get-RelativePath -FullPath $file.FullName
    if ($rel -match '(^|[\\/])(target|\.git)([\\/]|$)') {
        continue
    }
    if ($file.Name.Equals('package.json', [System.StringComparison]::OrdinalIgnoreCase)) {
        Add-Failure "${rel}: forbidden file package.json"
        continue
    }
    if ($forbiddenExts -contains $file.Extension.ToLowerInvariant()) {
        Add-Failure "${rel}: forbidden web asset extension '$($file.Extension)'"
    }
}

$cratesIoTargets = New-Object System.Collections.Generic.List[string]
if (Test-Path -LiteralPath $rootManifest) {
    $cratesIoTargets.Add($rootManifest) | Out-Null
}
if (Test-Path -LiteralPath $cargoLock) {
    $cratesIoTargets.Add($cargoLock) | Out-Null
}
if (Test-Path -LiteralPath $cratesDir) {
    foreach ($file in @(Get-ChildItem -LiteralPath $cratesDir -Recurse -File)) {
        $rel = Get-RelativePath -FullPath $file.FullName
        if ($rel -notmatch '(^|[\\/])target([\\/]|$)') {
            $cratesIoTargets.Add($file.FullName) | Out-Null
        }
    }
}
foreach ($targetPath in $cratesIoTargets) {
    $rel = Get-RelativePath -FullPath $targetPath
    $lines = Get-Content -LiteralPath $targetPath -Encoding UTF8
    if ($null -eq $lines) {
        continue
    }
    $lineNo = 0
    foreach ($line in @($lines)) {
        $lineNo++
        if ($line -match 'crates\.io') {
            Add-Failure "${rel}:${lineNo}: forbidden reference to crates.io"
        }
    }
}

$srcForbidden = @(
    @{ Name = 'unwrap('; Pattern = '\.unwrap\(' },
    @{ Name = 'expect('; Pattern = '\.expect\(' },
    @{ Name = 'panic!('; Pattern = '\bpanic!\s*\(' },
    @{ Name = 'TODO';    Pattern = '\bTODO\b' },
    @{ Name = 'FIXME';   Pattern = '\bFIXME\b' }
)
foreach ($manifest in $crateManifests) {
    $srcDir = Join-Path $manifest.Directory.FullName 'src'
    Test-PatternInFiles -Directory $srcDir -Rules $srcForbidden -CaseSensitive $true
}

$cargoCmd = Get-Command cargo -ErrorAction SilentlyContinue
if ($null -eq $cargoCmd) {
    Add-Failure 'cargo: command not found'
} else {
    Push-Location $repoRoot
    $prevPref = $ErrorActionPreference
    try {
        # PowerShell 5.1 co the xem stderr cua native command la loi khi Stop.
        $ErrorActionPreference = 'Continue'
        & cargo build --offline 2>&1 | Out-String | Out-Null
        if ($LASTEXITCODE -ne 0) {
            Add-Failure "cargo build --offline failed with exit code $LASTEXITCODE"
        }
    } finally {
        $ErrorActionPreference = $prevPref
        Pop-Location
    }
}

if ($failures.Count -gt 0) {
    Write-Host 'check-arch: FAIL'
    foreach ($failure in $failures) {
        Write-Host "  - $failure"
    }
    exit 1
}

Write-Host 'check-arch: PASS'
exit 0

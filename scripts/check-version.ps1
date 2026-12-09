Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot

function Get-SectionVersion {
    param(
        [string]$Path,
        [string]$SectionName
    )
    $lines = Get-Content -LiteralPath $Path -Encoding UTF8
    $inSection = $false
    foreach ($raw in $lines) {
        $line = ($raw -replace '#.*$', '').Trim()
        if ($line.Length -eq 0) {
            continue
        }
        if ($line -cmatch '^\[(.+)\]$') {
            $inSection = ($Matches[1].Trim() -ceq $SectionName)
            continue
        }
        if ($inSection -and $line -cmatch '^version\s*=\s*"([^"]+)"$') {
            return $Matches[1]
        }
        if ($inSection -and $line -cmatch '^version\.workspace\s*=\s*true$') {
            return '__WORKSPACE__'
        }
    }
    return $null
}

$rootCargo = Join-Path $repoRoot 'Cargo.toml'
$rootVersion = Get-SectionVersion -Path $rootCargo -SectionName 'workspace.package'
if ([string]::IsNullOrWhiteSpace($rootVersion) -or $rootVersion -eq '__WORKSPACE__') {
    Write-Host "check-version: FAIL (missing [workspace.package] version in Cargo.toml)"
    exit 1
}

$crates = @('tw-core', 'tw-provider', 'tw-ui-win', 'tw-global', 'tw-app')
$mismatches = New-Object System.Collections.Generic.List[string]
foreach ($name in $crates) {
    $manifest = Join-Path $repoRoot "crates\$name\Cargo.toml"
    $v = Get-SectionVersion -Path $manifest -SectionName 'package'
    if ($v -eq '__WORKSPACE__') {
        $v = $rootVersion
    }
    if ($v -cne $rootVersion) {
        $mismatches.Add("${name}: found '$v', expected '$rootVersion'") | Out-Null
    }
}

if ($mismatches.Count -gt 0) {
    Write-Host "check-version: FAIL"
    foreach ($m in $mismatches) {
        Write-Host "  - $m"
    }
    exit 1
}

Write-Host "check-version: PASS ($rootVersion)"
exit 0

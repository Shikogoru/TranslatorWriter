Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $env:PATH = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' +
                [Environment]::GetEnvironmentVariable('Path', 'User')
}

function Get-WorkspaceVersion {
    param([string]$CargoPath)
    $lines = Get-Content -LiteralPath $CargoPath -Encoding UTF8
    $inSection = $false
    foreach ($raw in $lines) {
        $line = ($raw -replace '#.*$', '').Trim()
        if ($line.Length -eq 0) {
            continue
        }
        if ($line -cmatch '^\[(.+)\]$') {
            $inSection = ($Matches[1].Trim() -ceq 'workspace.package')
            continue
        }
        if ($inSection -and $line -cmatch '^version\s*=\s*"([^"]+)"$') {
            return $Matches[1]
        }
    }
    throw "Missing [workspace.package] version in $CargoPath"
}

$version = Get-WorkspaceVersion -CargoPath (Join-Path $repoRoot 'Cargo.toml')

Get-Process TranslatorWriter, TranslatorInput, tw-app, tw-global -ErrorAction SilentlyContinue | Stop-Process -Force

Push-Location $repoRoot
try {
    & cargo build --release --offline
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build --release --offline failed with exit code $LASTEXITCODE"
    }

    $distDir = Join-Path $repoRoot 'dist'
    New-Item -ItemType Directory -Force -Path $distDir | Out-Null

    Get-ChildItem -LiteralPath $distDir -Filter '*.exe' -File -ErrorAction SilentlyContinue | Remove-Item -Force
    foreach ($staleName in @('icon.ico', 'README.txt', 'version.txt')) {
        $stalePath = Join-Path $distDir $staleName
        if (Test-Path -LiteralPath $stalePath) {
            Remove-Item -LiteralPath $stalePath -Force
        }
    }
    Get-ChildItem -LiteralPath $distDir -Filter 'TranslatorWriter-*-win64.zip' -File -ErrorAction SilentlyContinue |
        Remove-Item -Force

    $bundleDir = Join-Path $distDir 'TranslatorWriter'
    if (Test-Path -LiteralPath $bundleDir) {
        Remove-Item -LiteralPath $bundleDir -Recurse -Force
    }
    New-Item -ItemType Directory -Force -Path $bundleDir | Out-Null

    $releaseDir = Join-Path $repoRoot 'target\release'
    Copy-Item -LiteralPath (Join-Path $releaseDir 'tw-global.exe') -Destination (Join-Path $bundleDir 'TranslatorWriter.exe') -Force
    Copy-Item -LiteralPath (Join-Path $releaseDir 'tw-app.exe') -Destination (Join-Path $bundleDir 'TranslatorInput.exe') -Force
    Copy-Item -LiteralPath (Join-Path $repoRoot 'assets\icon.ico') -Destination (Join-Path $bundleDir 'icon.ico') -Force
    Copy-Item -LiteralPath (Join-Path $repoRoot 'README.md') -Destination (Join-Path $bundleDir 'README.txt') -Force
    [System.IO.File]::WriteAllText(
        (Join-Path $bundleDir 'version.txt'),
        "TranslatorWriter $version`r`n",
        (New-Object System.Text.UTF8Encoding $false)
    )

    $zipPath = Join-Path $distDir "TranslatorWriter-$version-win64.zip"
    Compress-Archive -LiteralPath $bundleDir -DestinationPath $zipPath -Force

    Write-Host "build-release: OK ($version) -> $bundleDir ($zipPath)"
} finally {
    Pop-Location
}

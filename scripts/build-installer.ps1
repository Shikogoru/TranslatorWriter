Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot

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

& (Join-Path $PSScriptRoot 'build-release.ps1')
if ($LASTEXITCODE -ne 0) {
    throw "build-release.ps1 failed with exit code $LASTEXITCODE"
}

$distDir = Join-Path $repoRoot 'dist'
$bundleDir = Join-Path $distDir 'TranslatorWriter'
$installerDir = Join-Path $repoRoot 'installer'

Get-ChildItem -LiteralPath $distDir -Filter 'TranslatorWriter-*-win64-setup' -Directory -ErrorAction SilentlyContinue |
    Remove-Item -Recurse -Force
Get-ChildItem -LiteralPath $distDir -Filter 'TranslatorWriter-*-win64-setup.zip' -File -ErrorAction SilentlyContinue |
    Remove-Item -Force

$setupDir = Join-Path $distDir "TranslatorWriter-$version-win64-setup"
New-Item -ItemType Directory -Force -Path $setupDir | Out-Null

foreach ($item in @('TranslatorWriter.exe', 'TranslatorInput.exe', 'icon.ico', 'README.txt', 'version.txt')) {
    Copy-Item -LiteralPath (Join-Path $bundleDir $item) -Destination (Join-Path $setupDir $item) -Force
}
foreach ($scriptItem in @('install.ps1', 'install.cmd', 'uninstall.ps1', 'uninstall.cmd')) {
    Copy-Item -LiteralPath (Join-Path $installerDir $scriptItem) -Destination (Join-Path $setupDir $scriptItem) -Force
}

$setupZip = Join-Path $distDir "TranslatorWriter-$version-win64-setup.zip"
Compress-Archive -LiteralPath $setupDir -DestinationPath $setupZip -Force

Write-Host "build-installer: OK ($version) -> $setupDir ($setupZip)"

param(
    [string]$TargetDir = (Join-Path $env:LOCALAPPDATA 'Programs\TranslatorWriter'),
    [switch]$PurgeData
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$running = Get-Process TranslatorWriter, TranslatorInput, tw-app, tw-global -ErrorAction SilentlyContinue
if ($running) {
    $running | Stop-Process -Force
    Start-Sleep -Milliseconds 300
}

$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
if (Test-Path -LiteralPath $runKey) {
    Remove-ItemProperty -LiteralPath $runKey -Name 'TranslatorWriter' -ErrorAction SilentlyContinue
}

$startMenuDir = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
foreach ($name in @('TranslatorWriter.lnk', 'TranslatorInput.lnk')) {
    $lnk = Join-Path $startMenuDir $name
    if (Test-Path -LiteralPath $lnk) {
        Remove-Item -LiteralPath $lnk -Force
    }
}

$desktopDir = [Environment]::GetFolderPath('Desktop')
if (-not [string]::IsNullOrWhiteSpace($desktopDir)) {
    foreach ($name in @('TranslatorWriter.lnk', 'TranslatorInput.lnk')) {
        $desktopLnk = Join-Path $desktopDir $name
        if (Test-Path -LiteralPath $desktopLnk) {
            Remove-Item -LiteralPath $desktopLnk -Force
        }
    }
}

$resolvedTarget = [System.IO.Path]::GetFullPath($TargetDir)
if (Test-Path -LiteralPath $resolvedTarget) {
    Remove-Item -LiteralPath $resolvedTarget -Recurse -Force
}

$dataDir = Join-Path $env:APPDATA 'TranslatorWriter'
$dataStatus = "kept ($dataDir)"
if ($PurgeData) {
    if (Test-Path -LiteralPath $dataDir) {
        Remove-Item -LiteralPath $dataDir -Recurse -Force
    }
    $dataStatus = "purged ($dataDir)"
}

Write-Host "Uninstalled: $resolvedTarget"
Write-Host "Data:        $dataStatus"

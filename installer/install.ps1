param(
    [string]$TargetDir = (Join-Path $env:LOCALAPPDATA 'Programs\TranslatorWriter'),
    [switch]$NoAutostart,
    [switch]$DesktopShortcut
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Resolve-SourceFile {
    param(
        [string]$Dir,
        [string]$Preferred,
        [string]$Fallback
    )
    $p1 = Join-Path $Dir $Preferred
    if (Test-Path -LiteralPath $p1) {
        return $p1
    }
    if (-not [string]::IsNullOrEmpty($Fallback)) {
        $p2 = Join-Path $Dir $Fallback
        if (Test-Path -LiteralPath $p2) {
            return $p2
        }
    }
    throw "Thieu tep cai dat bat buoc: $p1"
}

$sourceDir = $PSScriptRoot
if (-not (Test-Path -LiteralPath (Join-Path $sourceDir 'icon.ico'))) {
    $fallbackDir = Join-Path (Split-Path -Parent $PSScriptRoot) 'dist\TranslatorWriter'
    if (Test-Path -LiteralPath (Join-Path $fallbackDir 'icon.ico')) {
        $sourceDir = $fallbackDir
    }
}

$srcWriter = Resolve-SourceFile -Dir $sourceDir -Preferred 'TranslatorWriter.exe' -Fallback 'tw-global.exe'
$srcInput = Resolve-SourceFile -Dir $sourceDir -Preferred 'TranslatorInput.exe' -Fallback 'tw-app.exe'
$srcIcon = Resolve-SourceFile -Dir $sourceDir -Preferred 'icon.ico' -Fallback ''
$srcReadme = Resolve-SourceFile -Dir $sourceDir -Preferred 'README.txt' -Fallback ''
$srcVersion = Resolve-SourceFile -Dir $sourceDir -Preferred 'version.txt' -Fallback ''

$running = Get-Process TranslatorWriter, TranslatorInput, tw-app, tw-global -ErrorAction SilentlyContinue
if ($running) {
    $running | Stop-Process -Force
    Start-Sleep -Milliseconds 300
}

New-Item -ItemType Directory -Force -Path $TargetDir | Out-Null
$resolvedTarget = [System.IO.Path]::GetFullPath($TargetDir)

$dstWriter = Join-Path $resolvedTarget 'TranslatorWriter.exe'
$dstInput = Join-Path $resolvedTarget 'TranslatorInput.exe'
$dstIcon = Join-Path $resolvedTarget 'icon.ico'

Copy-Item -LiteralPath $srcWriter -Destination $dstWriter -Force
Copy-Item -LiteralPath $srcInput -Destination $dstInput -Force
Copy-Item -LiteralPath $srcIcon -Destination $dstIcon -Force
Copy-Item -LiteralPath $srcReadme -Destination (Join-Path $resolvedTarget 'README.txt') -Force
Copy-Item -LiteralPath $srcVersion -Destination (Join-Path $resolvedTarget 'version.txt') -Force

$startMenuDir = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
New-Item -ItemType Directory -Force -Path $startMenuDir | Out-Null
$writerShortcut = Join-Path $startMenuDir 'TranslatorWriter.lnk'
$inputShortcut = Join-Path $startMenuDir 'TranslatorInput.lnk'

$shell = New-Object -ComObject WScript.Shell

$scWriter = $shell.CreateShortcut($writerShortcut)
$scWriter.TargetPath = $dstWriter
$scWriter.WorkingDirectory = $resolvedTarget
$scWriter.IconLocation = $dstIcon
$scWriter.Description = 'TranslatorWriter — Dich vung chon'
$scWriter.Save()

$scInput = $shell.CreateShortcut($inputShortcut)
$scInput.TargetPath = $dstInput
$scInput.WorkingDirectory = $resolvedTarget
$scInput.IconLocation = $dstIcon
$scInput.Description = 'TranslatorInput — Trinh soan thao phu'
$scInput.Save()

$desktopShortcutPath = $null
if ($DesktopShortcut) {
    $desktopDir = [Environment]::GetFolderPath('Desktop')
    if (-not [string]::IsNullOrWhiteSpace($desktopDir)) {
        New-Item -ItemType Directory -Force -Path $desktopDir | Out-Null
        $desktopShortcutPath = Join-Path $desktopDir 'TranslatorWriter.lnk'
        $desktopSc = $shell.CreateShortcut($desktopShortcutPath)
        $desktopSc.TargetPath = $dstWriter
        $desktopSc.WorkingDirectory = $resolvedTarget
        $desktopSc.IconLocation = $dstIcon
        $desktopSc.Description = 'TranslatorWriter — Dich vung chon'
        $desktopSc.Save()
    }
}

$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$autostartStatus = 'OFF (-NoAutostart)'
if (-not $NoAutostart) {
    if (-not (Test-Path -LiteralPath $runKey)) {
        New-Item -Path $runKey -Force | Out-Null
    }
    $runValue = "`"$dstWriter`""
    Set-ItemProperty -LiteralPath $runKey -Name 'TranslatorWriter' -Value $runValue
    $autostartStatus = "ON ($runValue)"
}

Write-Host "Installed:       $resolvedTarget"
Write-Host "StartMenuWriter: $writerShortcut"
Write-Host "StartMenuInput:  $inputShortcut"
if ($desktopShortcutPath) {
    Write-Host "Desktop:         $desktopShortcutPath"
}
Write-Host "Autostart:       $autostartStatus"

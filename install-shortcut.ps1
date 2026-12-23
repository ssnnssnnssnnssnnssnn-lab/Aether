# Creates a Windows Start Menu shortcut for Aether.
# Usage: powershell -ExecutionPolicy Bypass -File install-shortcut.ps1
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$exe = Join-Path $root "target\release\aether.exe"
if (-not (Test-Path $exe)) {
    Write-Host "Release binary not found at $exe - build with 'cargo build --release' first."
    exit 1
}

$shortcutDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
if (-not (Test-Path $shortcutDir)) { New-Item -ItemType Directory -Path $shortcutDir | Out-Null }
$linkPath = Join-Path $shortcutDir "Aether.lnk"

$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($linkPath)
$shortcut.TargetPath = $exe
$shortcut.WorkingDirectory = $root
$shortcut.Description = "Aether - native desktop chat client (Discord-style dark UI)"
$shortcut.IconLocation = "$exe,0"
$shortcut.Save()

# Keep the redistributable WebView2 loader next to the exe (wry imports it statically).
$loader = Join-Path $root "vendor\WebView2Loader.dll"
if (Test-Path $loader) {
    $exeDir = Split-Path -Path $exe -Parent
    Copy-Item -Path $loader -Destination $exeDir -Force
    Write-Host "Copied WebView2Loader.dll next to the executable."
} else {
    Write-Warning "vendor\WebView2Loader.dll missing; the browser sign-in window may not load."
}

Write-Host "Start Menu shortcut created: $linkPath"
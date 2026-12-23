#requires -Version 5.1
<#
.SYNOPSIS
    Builds the release binary and the Windows installer for Aether.

.DESCRIPTION
    Requires Rust (cargo) and Inno Setup 6 (ISCC.exe). If Inno Setup is not
    installed yet, the script tells you how to install it (or set ISCC_PATH).

.PARAMETER Version
    Installer version. Defaults to the [workspace.package] version in Cargo.toml.

.PARAMETER SkipBuild
    Reuse an existing target\release\aether.exe instead of running cargo build.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1
#>
param(
    [string]$Version = "",
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not $Version) {
    $cargo = Get-Content (Join-Path $root "Cargo.toml") -Raw
    if ($cargo -match '(?ms)\[workspace\.package\].*?version\s*=\s*"([^"]+)"') {
        $Version = $Matches[1]
    } else {
        $Version = "0.1.0"
    }
}

if (-not $SkipBuild) {
    Write-Host "==> cargo build --release --locked"
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed (exit $LASTEXITCODE)" }
}

$required = @(
    (Join-Path $root "target\release\aether.exe"),
    (Join-Path $root "vendor\WebView2Loader.dll"),
    (Join-Path $root "assets\aether.ico"),
    (Join-Path $root "installer\aether.iss")
)
foreach ($f in $required) {
    if (-not (Test-Path $f)) { throw "Missing required file: $f" }
}

$isccCandidates = @()
if ($env:ISCC_PATH) { $isccCandidates += $env:ISCC_PATH }
$cmd = Get-Command iscc -ErrorAction SilentlyContinue
if ($cmd) { $isccCandidates += $cmd.Source }
$isccCandidates += @(
    (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe"),
    "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
    "C:\Program Files\Inno Setup 6\ISCC.exe"
)
$iscc = $isccCandidates | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $iscc) {
    throw "Inno Setup 6 (ISCC.exe) was not found. Install it with:`n  winget install --id JRSoftware.InnoSetup -e`nor set ISCC_PATH to ISCC.exe."
}

$dist = Join-Path $root "dist"
New-Item -ItemType Directory -Force -Path $dist | Out-Null

Write-Host "==> Compiling installer Aether-Setup-$Version.exe"
& $iscc "/DAppVersion=$Version" "/O$dist" (Join-Path $root "installer\aether.iss")
if ($LASTEXITCODE -ne 0) { throw "ISCC failed (exit $LASTEXITCODE)" }

$installer = Join-Path $dist "Aether-Setup-$Version.exe"
if (-not (Test-Path $installer)) { throw "Installer was not produced: $installer" }

$hash = (Get-FileHash -Algorithm SHA256 $installer).Hash.ToLowerInvariant()
$sizeMb = [math]::Round((Get-Item $installer).Length / 1MB, 2)
"$hash  Aether-Setup-$Version.exe" | Set-Content (Join-Path $dist "SHA256SUMS-$Version.txt") -Encoding ASCII

Write-Host ""
Write-Host "Installer: $installer"
Write-Host "Size:      $sizeMb MB"
Write-Host "SHA-256:   $hash"

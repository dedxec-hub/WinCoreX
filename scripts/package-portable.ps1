param(
    [string]$Target = "release",
    [switch]$SkipArchive,
    [string]$OutputDir = ""
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $root "src-tauri\target\$Target\WinCoreX.exe"
if (-not (Test-Path -LiteralPath $exe)) {
    throw "Release executable not found: $exe. Run 'npm.cmd run desktop:build' first."
}

# Output directory: a custom -OutputDir, or the default release/ folder used by
# the GitHub release workflow.
$outRoot = if ($OutputDir) { $OutputDir } else { Join-Path $root "release" }
$output = Join-Path $outRoot "WinCore X Portable"
if (Test-Path -LiteralPath $output) {
    Remove-Item -LiteralPath $output -Recurse -Force
}
New-Item -ItemType Directory -Path $output -Force | Out-Null

Copy-Item -LiteralPath $exe -Destination (Join-Path $output "WinCoreX.exe")
$engineResources = Join-Path $root "src-tauri\resources\xecdi"
if (Test-Path -LiteralPath $engineResources) {
    Copy-Item -LiteralPath $engineResources -Destination (Join-Path $output "xecdi") -Recurse
}
Set-Content -LiteralPath (Join-Path $output "portable.marker") -Value "WinCore X portable build" -Encoding UTF8
Set-Content -LiteralPath (Join-Path $output "README.txt") -Value @"
WinCore X - Portable Edition
============================

Run WinCoreX.exe directly. No installation is required.

Settings, history and rollback backups are stored in the WinCoreX-Data folder
next to the executable. Windows 10 or 11 and the Microsoft Edge WebView2
Runtime are required.

For full functionality (cleanup, DNS, firewall, Defender, services) launch
WinCore X as administrator. WinCore X requests elevation only for individual
operations and never bypasses Windows security policies or tamper protection.

The xecdi folder contains the official GoodbyeDPI 0.2.2 engine, WinDivert
components and their license texts. Keep this folder next to WinCoreX.exe to
use XecDPI. XecDPI service/driver operations require explicit approval.
"@ -Encoding UTF8

$version = (Get-Content -Raw -Encoding UTF8 (Join-Path $root "package.json") | ConvertFrom-Json).version
# Custom output directory uses a fixed archive name for manual distribution;
# the default keeps the versioned name the GitHub release workflow expects.
$archiveName = if ($OutputDir) { "WinCore X Portable.zip" } else { "WinCoreX-$version-portable.zip" }
$archive = Join-Path $outRoot $archiveName
$packageItems = @(
    (Join-Path $output "WinCoreX.exe"),
    (Join-Path $output "portable.marker"),
    (Join-Path $output "README.txt")
)
if (Test-Path -LiteralPath (Join-Path $output "xecdi")) {
    $packageItems += (Join-Path $output "xecdi")
}
if (-not $SkipArchive) {
    if (Test-Path -LiteralPath $archive) {
        Remove-Item -LiteralPath $archive -Force
    }
    Compress-Archive -LiteralPath $packageItems -DestinationPath $archive -CompressionLevel Optimal
}

Write-Host "Portable build ready: $output"
if (-not $SkipArchive) {
    Write-Host "Archive: $archive"
}

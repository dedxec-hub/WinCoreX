param(
    [string]$Target = "release",
    [switch]$SkipArchive
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $root "src-tauri\target\$Target\WinCoreX.exe"
if (-not (Test-Path -LiteralPath $exe)) {
    throw "Release executable not found: $exe. Run 'npm.cmd run desktop:build' first."
}

$output = Join-Path $root "release\WinCore X Portable"
if (Test-Path -LiteralPath $output) {
    Remove-Item -LiteralPath $output -Recurse -Force
}
New-Item -ItemType Directory -Path $output -Force | Out-Null

Copy-Item -LiteralPath $exe -Destination (Join-Path $output "WinCoreX.exe")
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
"@ -Encoding UTF8

$version = (Get-Content -Raw -Encoding UTF8 (Join-Path $root "package.json") | ConvertFrom-Json).version
$archive = Join-Path $root "release\WinCoreX-$version-portable.zip"
if (-not $SkipArchive) {
    if (Test-Path -LiteralPath $archive) {
        Remove-Item -LiteralPath $archive -Force
    }
    Compress-Archive -LiteralPath (Join-Path $output "WinCoreX.exe"), (Join-Path $output "portable.marker"), (Join-Path $output "README.txt") -DestinationPath $archive -CompressionLevel Optimal
}

Write-Host "Portable build ready: $output"
if (-not $SkipArchive) {
    Write-Host "Archive: $archive"
}

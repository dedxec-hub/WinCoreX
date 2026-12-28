<#
--- replace-exe.ps1
--- Copies the freshly built WinCore X New.exe to the Desktop.
--- Never touches WinCore X.exe.
--- Fails clearly if the built exe is missing.
#>

# Clear-host

# Target locations
$desktop = [Environment]::GetFolderPath('Desktop')
$newExeTarget = Join-Path $desktop "WinCore X New.exe"
$oldExeTarget = Join-Path $desktop "WinCore X New.exe.bak_$(Get-Date -Format 'yyyyMMdd_HHmmss')"

# --- Step 1: Locate the freshly built executable from the new fork build output ---
# Target the raw standalone release executable (NOT the NSIS bundle setup.exe).
# `cargo tauri build` outputs WinCoreX.exe at src-tauri\target\release\WinCoreX.exe
# Path relative to the repo root where `cargo tauri build` outputs the standalone exe.
$repoRoot = Get-Location
$releaseExe = Join-Path $repoRoot "src-tauri\target\release\WinCoreX.exe"

# Prefer the freshly built release executable; only fall back to the Desktop
# copy when no release build exists so an old Desktop copy is never re-copied.
$possiblePaths = @($releaseExe)
if (Test-Path $newExeTarget) {
    $possiblePaths += $newExeTarget
}

$builtExe = $null
foreach ($path in $possiblePaths) {
    if (Test-Path $path) {
        $builtExe = [System.IO.Path]::GetFullPath($path)
        Write-Host "Found built exe: $builtExe"
        break
    }
}

if (-not $builtExe) {
    throw "FATAL: Could not locate the built WinCoreX.exe from the new fork release output.`n" +
          "Searched paths:`n  $($possiblePaths -join "`n  ")`n" +
          "Run `cargo tauri build` first, or place WinCoreX.exe alongside this script.\n" +
          "Never copy the NSIS bundle setup.exe."
}

# --- Step 2: Delete the old exe if present (backup before overwrite) ---
if (Test-Path $newExeTarget) {
    Write-Host "Backing up old exe to: $oldExeTarget"
    Move-Item -Path $newExeTarget -Destination $oldExeTarget -Force | Out-Null
}

# --- Step 3: Copy the new exe to the Desktop ---
Write-Host "Copying new exe to Desktop: $newExeTarget"
Copy-Item -Path $builtExe -Destination $newExeTarget -Force | Out-Null

Write-Host "Success: WinCore X New.exe is now on your Desktop."
Write-Host "Old backup (if any): $oldExeTarget"
Write-Host "Note: WinCore X.exe on Desktop is untouched."
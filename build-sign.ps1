param($KeyFile = "C:\Users\DedXecs\.tauri\WinCoreX.key")

Write-Host "Reading signing key from: $KeyFile"

$keyContent = Get-Content -Raw $KeyFile
$keyContent = $keyContent.Trim()

Write-Host "Key content length: $($keyContent.Length)"

# Set the environment variable
[System.Environment]::SetEnvironmentVariable("TAURI_SIGNING_PRIVATE_KEY", $keyContent, "User")

Write-Host "TAURI_SIGNING_PRIVATE_KEY set successfully"
Write-Host "Key length: $($keyContent.Length) characters"

# Now run the Tauri build
Write-Host "Starting Tauri build..."
cmd /c "cd C:\Users\DedXecs\Desktop\WinCore X Lite && npm run tauri build"
Write-Host "Build completed"
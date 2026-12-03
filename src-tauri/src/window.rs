use crate::error::{ApiError, ApiResult};
use crate::powershell::{is_admin, open_path, quote_ps};
use std::fs;
use std::path::Path;
use tauri::{AppHandle, Manager};

pub fn relaunch_as_admin(app: &AppHandle) -> ApiResult<()> {
    if is_admin() {
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|error| ApiError::io(error.to_string()))?;
    let pid = std::process::id();
    let script_path =
        std::env::temp_dir().join(format!("wincorex-relaunch-{}.ps1", uuid::Uuid::new_v4()));

    // The elevated window cannot start while the current instance still owns
    // the single-instance lock, so an elevated helper waits for this process
    // to exit before launching the new administrator instance.
    let script = format!(
        r#"
$ErrorActionPreference = 'SilentlyContinue'
$deadline = (Get-Date).AddSeconds(60)
while ((Get-Process -Id {pid} -ErrorAction SilentlyContinue) -and (Get-Date) -lt $deadline) {{
  Start-Sleep -Milliseconds 200
}}
Start-Sleep -Milliseconds 500
Start-Process -FilePath {exe}
Remove-Item -LiteralPath {script} -Force -ErrorAction SilentlyContinue
"#,
        pid = pid,
        exe = quote_ps(&exe.to_string_lossy()),
        script = quote_ps(&script_path.to_string_lossy())
    );

    // Windows PowerShell 5 resolves UTF-8 scripts with a BOM reliably.
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(script.as_bytes());
    fs::write(&script_path, bytes).map_err(|error| ApiError::io(error.to_string()))?;

    let parameters = format!(
        "-NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -WindowStyle Hidden -File \"{}\"",
        script_path.display()
    );
    if let Err(error) = open_path(Path::new("powershell.exe"), Some(&parameters), true) {
        let _ = fs::remove_file(&script_path);
        return Err(error);
    }

    for window in app.webview_windows().values() {
        let _ = window.close();
    }
    app.exit(0);
    Ok(())
}

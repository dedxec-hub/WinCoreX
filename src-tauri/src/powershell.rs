use crate::error::{ApiError, ApiResult};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use std::fs;
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;
use uuid::Uuid;
use wait_timeout::ChildExt;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const PRELUDE: &str = r#"
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$WarningPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$OutputEncoding = [Console]::OutputEncoding
"#;

pub fn is_admin() -> bool {
    unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
}

fn powershell(exe_args: &[&str]) -> Command {
    let mut command = Command::new("powershell.exe");
    command
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
        ])
        .args(exe_args)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

fn read_pipe<R: Read + Send + 'static>(mut pipe: R) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut buffer = Vec::new();
        let _ = pipe.read_to_end(&mut buffer);
        String::from_utf8_lossy(&buffer).to_string()
    })
}

fn run_and_wait(
    mut child: std::process::Child,
    timeout: Duration,
) -> ApiResult<(bool, String, String)> {
    let stdout = child
        .stdout
        .take()
        .map(read_pipe)
        .unwrap_or_else(|| thread::spawn(String::new));
    let stderr = child
        .stderr
        .take()
        .map(read_pipe)
        .unwrap_or_else(|| thread::spawn(String::new));

    let status = match child.wait_timeout(timeout) {
        Ok(Some(status)) => status,
        Ok(None) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(ApiError::new("timeout", "İşlem zaman aşımına uğradı."));
        }
        Err(error) => {
            return Err(ApiError::io(error.to_string()));
        }
    };
    let out = stdout.join().unwrap_or_default();
    let err = stderr.join().unwrap_or_default();
    Ok((status.success(), out, err))
}

fn diagnose_error(code: &str, stderr: &str, stdout: &str) -> ApiError {
    let combined = format!("{}\n{}", stderr, stdout);
    let lower = combined.to_lowercase();
    let message = if lower.contains("access is denied")
        || lower.contains("erişim engellendi")
        || lower.contains("erişim reddedildi")
        || lower.contains("requires elevation")
    {
        "İşlem için yönetici izni gerekiyor veya Windows bu işlemi engelledi."
    } else if lower.contains("tamper")
        || lower.contains("kurcalama")
        || lower.contains("antivirus")
        || lower.contains("defender")
    {
        "Windows Defender veya kurcalama koruması bu değişikliği engelledi."
    } else if lower.contains("cancel") || lower.contains("iptal") {
        "İşlem iptal edildi."
    } else {
        "Sistem komutu başarısız oldu."
    };
    let mut error = ApiError::command(message, combined);
    error.code = code.to_string();
    error
}

pub fn run_script(script: &str, admin_required: bool, timeout_secs: u64) -> ApiResult<String> {
    if admin_required && !is_admin() {
        return run_elevated(script, timeout_secs);
    }
    let full_script = format!("{PRELUDE}\n{script}\n");
    let mut child = powershell(&["-Command", "-"])
        .spawn()
        .map_err(|error| ApiError::io(format!("PowerShell başlatılamadı: {error}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(full_script.as_bytes())
            .map_err(|error| ApiError::io(format!("PowerShell girdisi yazılamadı: {error}")))?;
    }
    let (success, stdout, stderr) = run_and_wait(child, Duration::from_secs(timeout_secs))?;
    if success {
        Ok(stdout)
    } else {
        Err(diagnose_error("command_failed", &stderr, &stdout))
    }
}

fn ps_escape_single(value: &str) -> String {
    value.replace('\'', "''")
}

fn run_elevated(script: &str, timeout_secs: u64) -> ApiResult<String> {
    let temp_dir = std::env::temp_dir().join(format!("wincorex-elevated-{}", Uuid::new_v4()));
    fs::create_dir_all(&temp_dir).map_err(|error| ApiError::io(error.to_string()))?;
    let script_path = temp_dir.join("operation.ps1");
    let output_path = temp_dir.join("output.txt");
    let status_path = temp_dir.join("status.txt");

    let wrapped = format!(
        "{PRELUDE}\n$WinCoreXOut = '{}'\n$WinCoreXStatus = '{}'\ntry {{\n  $WinCoreXResult = & {{\n{}\n  }} 2>&1 | Out-String\ntry {{ [IO.File]::WriteAllText($WinCoreXOut, $WinCoreXResult, [Text.UTF8Encoding]::new($false)) }} catch {{}}\n  [IO.File]::WriteAllText($WinCoreXStatus, '0', [Text.UTF8Encoding]::new($false))\n}} catch {{\n  try {{ [IO.File]::WriteAllText($WinCoreXOut, ($_ | Out-String), [Text.UTF8Encoding]::new($false)) }} catch {{}}\n  [IO.File]::WriteAllText($WinCoreXStatus, '1', [Text.UTF8Encoding]::new($false))\n}}\n",
        ps_escape_single(&output_path.to_string_lossy()),
        ps_escape_single(&status_path.to_string_lossy()),
        script
    );

    // Windows PowerShell 5 resolves UTF-8 scripts with a BOM reliably.
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(wrapped.as_bytes());
    fs::write(&script_path, bytes).map_err(|error| ApiError::io(error.to_string()))?;

    let launch_script = format!(
        "$ErrorActionPreference='Stop'; $p = Start-Process -FilePath 'powershell.exe' -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList @('-NoLogo','-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-File','{}'); if ($null -eq $p) {{ exit 1 }}; exit $p.ExitCode",
        ps_escape_single(&script_path.to_string_lossy())
    );
    let encoded = STANDARD.encode(
        launch_script
            .encode_utf16()
            .flat_map(|value| value.to_le_bytes())
            .collect::<Vec<u8>>(),
    );

    let child = powershell(&["-EncodedCommand", &encoded])
        .spawn()
        .map_err(|error| ApiError::io(format!("Yönetici işlemi başlatılamadı: {error}")))?;
    let (_, outer_stdout, outer_stderr) =
        match run_and_wait(child, Duration::from_secs(timeout_secs)) {
            Ok(value) => value,
            Err(error) => {
                let _ = fs::remove_dir_all(&temp_dir);
                return Err(error);
            }
        };

    let status = fs::read_to_string(&status_path).ok();
    let output = fs::read_to_string(&output_path).unwrap_or_default();
    let _ = fs::remove_dir_all(&temp_dir);

    let Some(status) = status else {
        let combined = format!("{outer_stderr}\n{outer_stdout}").to_lowercase();
        if combined.contains("cancel") || combined.contains("1223") || combined.contains("iptal") {
            return Err(ApiError::uac_cancelled());
        }
        return Err(diagnose_error(
            "elevation_failed",
            &outer_stderr,
            &outer_stdout,
        ));
    };

    if status.trim() == "0" {
        Ok(output)
    } else {
        Err(diagnose_error("command_failed", &output, &outer_stderr))
    }
}

pub fn open_path(path: &Path, parameters: Option<&str>, elevated: bool) -> ApiResult<()> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let operation = if elevated { "runas" } else { "open" };
    let operation_wide = wide(operation);
    let path_wide = wide(&path.to_string_lossy());
    let params_wide = parameters.map(wide);
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation_wide.as_ptr(),
            path_wide.as_ptr(),
            params_wide
                .as_ref()
                .map(|value| value.as_ptr())
                .unwrap_or(std::ptr::null()),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if result <= 32 {
        if result == 5 {
            return Err(ApiError::admin(
                "Windows bu işlem için yönetici izni istedi.",
            ));
        }
        return Err(
            ApiError::new("launch_failed", "Harici uygulama başlatılamadı.")
                .with_detail(format!("ShellExecuteW: {result}")),
        );
    }
    Ok(())
}

pub fn open_url(url: &str) -> ApiResult<()> {
    if !url.starts_with("https://") {
        return Err(ApiError::validation("Yalnızca HTTPS adresleri açılabilir."));
    }
    open_path(Path::new(url), None, false)
}

pub fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

#[allow(dead_code)]
pub fn run_hidden(program: &str, args: &[&str], timeout_secs: u64) -> ApiResult<String> {
    let child = Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| ApiError::io(format!("{program} başlatılamadı: {error}")))?;
    let (success, stdout, stderr) = run_and_wait(child, Duration::from_secs(timeout_secs))?;
    if success {
        Ok(stdout)
    } else {
        Err(diagnose_error("command_failed", &stderr, &stdout))
    }
}

pub fn quote_ps(value: &str) -> String {
    format!("'{}'", ps_escape_single(value))
}

#[allow(dead_code)]
pub fn existing_file(path: &Path) -> bool {
    path.is_file()
}

#[allow(dead_code)]
pub fn path_buf(value: &str) -> PathBuf {
    PathBuf::from(value)
}

use crate::error::{ApiError, ApiResult};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use std::fs;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;
use uuid::Uuid;
use wait_timeout::ChildExt;

/// Windows CREATE_NO_WINDOW flagu - pencere oluşturulmayı engeller
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// PowerShell önişlem metni - hata yönetimi ve encoding ayarları
const PRELUDE: &str = "$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; $WarningPreference = 'SilentlyContinue'; [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false); $OutputEncoding = [Console]::OutputEncoding";

// Whitelist of allowed PowerShell commands - used as an additional check.
// The primary security comes from script template usage, not command whitelisting.
const ALLOWED_POWERSHELL_COMMANDS: &[&str] = &[
    "Get-AppxPackage",
    "Get-AppxProvisionedPackage",
    "Get-StartApps",
    "Get-WinCoreDisplayName",
    "Resolve-WinCoreSid",
    "New-WinCorePackage",
    "Remove-AppxPackage",
    "Remove-AppxProvisionedPackage",
    "Get-Service",
    "Get-Process",
    "Get-ChildItem",
    "Select-Object",
    "ConvertTo-Json",
    "Where-Object",
    "ForEach-Object",
    "Measure-Object",
    "Set-Service",
    "Start-Service",
    "Stop-Service",
    "Get-Item",
    "Set-Item",
    "Remove-Item",
    "Test-Path",
    "Join-Path",
    "Split-Path",
    "Get-ChildItemProperty",
    "Set-ItemProperty",
    "Remove-ItemProperty",
    "Win32_Service",
    "ConvertFrom-Json",
    "Checkpoint-Computer",
];

/// External executables that internal templates invoke directly (for example
/// `& netsh.exe winsock reset`). These are not PowerShell cmdlets, so they are
/// tracked separately from the cmdlet whitelist.
const ALLOWED_EXTERNAL_COMMANDS: &[&str] = &[
    "netsh.exe",
    "sc.exe",
    "DISM.exe",
    "ipconfig.exe",
    "winget.exe",
    "powercfg.exe",
];

/// Whitelist validation: checks if command is in allowed list.
/// Comparison is case-insensitive because PowerShell is case-insensitive.
/// This is an additional safety check, not the primary security mechanism.
fn is_allowed_powershell_command(command: &str) -> bool {
    let command = command.trim();
    !command.is_empty()
        && ALLOWED_POWERSHELL_COMMANDS
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(command))
}

/// True for a token that can invoke a command: a `Verb-Noun` cmdlet/function
/// or an external executable ending in `.exe`.
fn is_command_token(word: &str) -> bool {
    if word.len() < 3 {
        return false;
    }
    let Some(first) = word.chars().next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    if word.to_ascii_lowercase().ends_with(".exe") {
        return true;
    }
    match word.split_once('-') {
        Some((verb, noun)) => {
            !verb.is_empty()
                && verb
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric())
                && noun
                    .chars()
                    .next()
                    .is_some_and(|character| character.is_ascii_alphabetic())
        }
        None => false,
    }
}

/// Validates and sanitizes PowerShell script input.
///
/// Security model: scripts are static templates owned by the application;
/// external/user values are interpolated only through the quoting helpers
/// (`quote_ps`, `ps_arg`). This function is a defence-in-depth check:
///
/// * empty scripts and scripts containing a NUL byte are rejected;
/// * the `&&` / `||` chaining operators are removed (PowerShell 5 does not
///   support them and they are never needed by the internal templates);
/// * the first command token must be a whitelisted cmdlet/function prefix or
///   a known external executable.
///
/// The previous implementation looked only at the first whitespace token that
/// started with a letter. That rejected legitimate templates beginning with a
/// variable assignment, `if`, `foreach`, `try`, `&`, `[` or `$`, which broke
/// DPI, cleanup, DNS and network reset operations. The check now locates the
/// first token that can actually invoke a command.
fn sanitize_powershell_script(script: &str) -> Result<String, ApiError> {
    let trimmed = script.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return Err(ApiError::validation(
            "Geçersiz PowerShell komutu. Sadece izin verilen komutlar çalıştırılabilir.",
        ));
    }

    // Remove dangerous command chaining operators that could be used for injection.
    let sanitized = trimmed.replace("&&", "").replace("||", "");

    let command = sanitized
        .split_whitespace()
        .map(|word| word.trim_matches(|character: char| "(){}[],;&|".contains(character)))
        .find(|word| is_command_token(word));

    // A script that only assigns variables or contains comments cannot invoke
    // anything, so there is nothing further to validate.
    let Some(command) = command else {
        return Ok(sanitized);
    };

    // Allow common cmdlet prefixes and whitelisted commands. Structural
    // keywords (`if`, `foreach`, `try`, ...) are skipped naturally because
    // they are not `Verb-Noun` command tokens.
    let lower = command.to_ascii_lowercase();
    let allowed_prefixes = [
        "get-", "set-", "remove-", "new-", "invoke-", "where-", "select-", "measure-", "convert-",
        "test-", "clear-", "start-", "stop-", "restart-",
    ];
    let has_allowed_prefix = allowed_prefixes
        .iter()
        .any(|prefix| lower.starts_with(*prefix));
    let is_whitelisted = is_allowed_powershell_command(command)
        || ALLOWED_EXTERNAL_COMMANDS
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(command));

    if !has_allowed_prefix && !is_whitelisted {
        return Err(ApiError::validation(
            "Geçersiz PowerShell komutu. Sadece izin verilen komutlar çalıştırılabilir.",
        ));
    }

    Ok(sanitized)
}

/// PowerShell komutunu çalıştıran güvenli fonksiyon.
/// Kullanıcı girdisini validate eder ve komut şablonlarını kullanır.
/// ps_escape_single tek tırnak işaretlerini çözse de, bu yeterli güvenlik sağlar.
/// Kullanıcı girdisi doğrudan çalıştırılabilir PowerShell kodu olarak kabul edilmez.
pub fn run_script(script: &str, admin_required: bool, timeout_secs: u64) -> ApiResult<String> {
    // Script'i validate et ve temizle
    let sanitized_script = match sanitize_powershell_script(script) {
        Ok(s) => s,
        Err(e) => return Err(e),
    };

    if admin_required && !is_admin() {
        return run_elevated(&sanitized_script, timeout_secs);
    }

    // Güvenli komut şablonu: validate edilmiş script ile birleştiriliyor
    // Kullanıcı girdisi doğrudan PowerShell'e interpolated değil, validate edilmiş hyle gönderiliyor
    let full_script = format!("{}\n{}\n", PRELUDE, sanitized_script);

    // Run the template from a UTF-8 (BOM) script file instead of stdin.
    // Windows PowerShell 5.1 does not reliably consume `-Command -` from a
    // redirected anonymous pipe: it falls back to interactive mode, echoes the
    // script and can leave the last pipeline unexecuted, which produced empty
    // output for the JSON based read-only commands. `-File` is deterministic
    // and mirrors the elevation path.
    let temp_dir = std::env::temp_dir().join(format!("wincorex-run-{}", Uuid::new_v4()));
    fs::create_dir_all(&temp_dir).map_err(|error| ApiError::io(error.to_string()))?;
    let script_path = temp_dir.join("operation.ps1");
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(full_script.as_bytes());
    fs::write(&script_path, bytes).map_err(|error| ApiError::io(error.to_string()))?;

    let script_path_str = script_path.to_string_lossy().to_string();
    let mut child = powershell(&["-File", &script_path_str])
        .spawn()
        .map_err(|error| ApiError::io(format!("PowerShell başlatılamadı: {error}")))?;
    // The script comes from a file; close stdin so the child never waits on it.
    drop(child.stdin.take());

    let outcome = run_and_wait(child, Duration::from_secs(timeout_secs));
    let _ = fs::remove_dir_all(&temp_dir);
    let (success, stdout, stderr) = outcome?;
    if success {
        Ok(stdout)
    } else {
        Err(diagnose_error("command_failed", &stderr, &stdout))
    }
}

/// Tek tırnak işaretlerini çift tırnak ile değiştirir.
/// Gerinci uyumluluk için tutuluyor, Primary security mechanism DEĞİL.
fn ps_escape_single(value: &str) -> String {
    value.replace('\'', "''")
}

/// Elevated (admin) modda script çalıştırma yolu.
fn run_elevated(script: &str, timeout_secs: u64) -> ApiResult<String> {
    let temp_dir = std::env::temp_dir().join(format!("wincorex-elevated-{}", Uuid::new_v4()));
    fs::create_dir_all(&temp_dir).map_err(|error| ApiError::io(error.to_string()))?;
    let script_path = temp_dir.join("operation.ps1");
    let output_path = temp_dir.join("output.txt");
    let status_path = temp_dir.join("status.txt");

    // Defense in depth: the caller already sanitizes, but never write an
    // unsanitized script to disk.
    let _sanitized = sanitize_powershell_script(script)?;

    // Use raw string for the PowerShell script template, then replace dynamic parts
    // Script template with placeholders {OUTPUT_PATH} and {STATUS_PATH}
    const SCRIPT_TEMPLATE: &str = r#"$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$WarningPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$OutputEncoding = [Console]::OutputEncoding
$WinCoreXOut = '{output_path}'
$WinCoreXStatus = '{status_path}'
try {
  $WinCoreXResult = & {
{script}
  } 2>&1 | Out-String
try {
  [IO.File]::WriteAllText($WinCoreXOut, $WinCoreXResult, [Text.UTF8Encoding]::new($false))
} catch {
}
[IO.File]::WriteAllText($WinCoreXStatus, '0', [Text.UTF8Encoding]::new($false))
} catch {
  try {
    [IO.File]::WriteAllText($WinCoreXOut, ($_ | Out-String), [Text.UTF8Encoding]::new($false))
  } catch {
}
[IO.File]::WriteAllText($WinCoreXStatus, '1', [Text.UTF8Encoding]::new($false))
}"#;

    let wrapped = SCRIPT_TEMPLATE
        .replace(
            "{output_path}",
            &ps_escape_single(&output_path.to_string_lossy()),
        )
        .replace(
            "{status_path}",
            &ps_escape_single(&status_path.to_string_lossy()),
        )
        .replace("{script}", script);

    // Windows PowerShell 5 resolves UTF-8 scripts with a BOM reliably.
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(wrapped.as_bytes());
    fs::write(&script_path, bytes).map_err(|error| ApiError::io(error.to_string()))?;

    let script_path_str = script_path.to_string_lossy().to_string();
    // Build launch script using format! for the path insertion
    let launch_script = elevation_launch_script(&script_path_str);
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
        let combined = format!("{}\n{}", outer_stderr, outer_stdout).to_lowercase();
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

fn elevation_launch_script(script_path: &str) -> String {
    format!(
        r#"$ErrorActionPreference='Stop'; $p = Start-Process -FilePath 'powershell.exe' -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList @('-NoLogo','-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-File','"{}"'); if ($null -eq $p) {{ exit 1 }}; exit $p.ExitCode"#,
        ps_escape_single(script_path)
    )
}

/// Kullanıcı mı yönetici mı kontrolü.
/// Diğer modüller tarafından kullanılır.
pub fn is_admin() -> bool {
    unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
}

/// PowerShell komutunu oluşturur.
fn powershell(exe_args: &[&str]) -> Command {
    let mut command = Command::new("powershell.exe");
    command
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-InputFormat",
            "Text",
            "-OutputFormat",
            "Text",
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

/// Mevcut públicas fonksiyonlar - diğer modüller tarafından kullanılır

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elevation_launcher_passes_execution_policy_and_file_as_separate_arguments() {
        let script = elevation_launch_script(r"C:\Users\O'Neil\Local Data\operation.ps1");
        assert!(script.contains(
            "'-ExecutionPolicy','Bypass','-File','\"C:\\Users\\O''Neil\\Local Data\\operation.ps1\"'"
        ));
    }

    #[test]
    fn run_and_wait_captures_both_stdout_and_stderr() {
        let child = Command::new("cmd.exe")
            .args(["/C", "echo out & echo err 1>&2"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn cmd.exe");
        let (success, stdout, stderr) =
            run_and_wait(child, Duration::from_secs(15)).expect("run cmd.exe");
        assert!(success, "cmd.exe should exit successfully");
        assert!(stdout.contains("out"), "stdout was: {stdout:?}");
        assert!(stderr.contains("err"), "stderr was: {stderr:?}");
    }

    #[test]
    fn sanitize_accepts_internal_script_shapes() {
        let scripts = [
            // Variable assignment followed by foreach.
            "$serviceNames = @('EMYDPIProxy')\nforeach ($name in $serviceNames) { Get-CimInstance Win32_Service }",
            // if-first driver template.
            "if (!(Test-Path -LiteralPath 'C:\\x')) { throw 'missing' }",
            // Start-Process-first template.
            "$p = Start-Process -FilePath 'x.exe' -PassThru",
            // External executable template.
            "& netsh.exe winsock reset",
            // try-first template.
            "try { Restart-Service -Name Dnscache -Force } catch { throw 'x' }",
            // Type accelerator / TLS template.
            "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12\n$url = 'https://example.com'\nInvoke-WebRequest -Uri $url",
            // Function definition template.
            "$script:freed = [int64]0\nfunction Clear-WinCoreFolder { param([string]$Path) }\nClear-WinCoreFolder 'C:\\Temp'",
            // DISM template.
            "$out = (& DISM.exe /Online /Cleanup-Image /RestoreHealth 2>&1 | Out-String)",
            // JSON pipeline template.
            "$items = @(Get-ChildItem -LiteralPath $env:TEMP)\n$items | ConvertTo-Json -Compress",
            // Power plan template starts with variable assignments then invokes powercfg.
            "$plans = @()\n$lines = @(& powercfg.exe /list 2>&1)\nforeach ($line in $lines) { }\n$plans | ConvertTo-Json -Compress",
        ];
        for script in scripts {
            assert!(
                sanitize_powershell_script(script).is_ok(),
                "internal script was rejected: {script}"
            );
        }
    }

    #[test]
    fn sanitize_rejects_unknown_commands() {
        assert!(sanitize_powershell_script("Evil-Command -Foo").is_err());
        assert!(sanitize_powershell_script("evil.exe /payload").is_err());
        assert!(sanitize_powershell_script("   ").is_err());
        assert!(sanitize_powershell_script("Get-Service\0").is_err());
    }

    #[test]
    fn sanitize_removes_command_chaining_operators() {
        let sanitized = sanitize_powershell_script(
            "Get-Service && Stop-Service -Name x || Remove-Item -Path y",
        )
        .expect("known commands should pass");
        assert!(!sanitized.contains("&&"));
        assert!(!sanitized.contains("||"));
        assert!(sanitized.contains("Get-Service"));
        assert!(sanitized.contains("Stop-Service"));
    }
}

#[allow(dead_code)]
pub fn existing_file(path: &Path) -> bool {
    path.is_file()
}

#[allow(dead_code)]
pub fn path_buf(value: &str) -> PathBuf {
    PathBuf::from(value)
}

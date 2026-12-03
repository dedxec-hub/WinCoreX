use crate::error::{ApiError, ApiResult};
use crate::powershell::{quote_ps, run_script};
use crate::storage::{RollbackAction, Storage};
use crate::types::ToolResult;
use std::time::Instant;

const NETWORK_KEYS: [&str; 3] = [
    "HKLM\\SYSTEM\\CurrentControlSet\\Services\\Tcpip\\Parameters",
    "HKLM\\SYSTEM\\CurrentControlSet\\Services\\Tcpip6\\Parameters",
    "HKLM\\SYSTEM\\CurrentControlSet\\Services\\NetBT\\Parameters",
];

fn export_commands(storage: &Storage, id: &str, tag: &str) -> (String, Vec<String>) {
    let mut script = String::new();
    let mut files = Vec::new();
    for (index, key) in NETWORK_KEYS.iter().enumerate() {
        let path = storage.backup_file(id, &format!("{tag}{index}.reg"));
        files.push(path.to_string_lossy().to_string());
        script.push_str(&format!(
            "& reg.exe export {} {} /y | Out-Null\nif ($LASTEXITCODE -ne 0) {{ throw 'Ağ ayarları yedeklenemedi.' }}\n",
            quote_ps(key),
            quote_ps(&path.to_string_lossy())
        ));
    }
    (script, files)
}

pub fn optimize(
    storage: &Storage,
    backup: bool,
    history_id: &str,
) -> ApiResult<(ToolResult, Option<RollbackAction>)> {
    let (backup_script, files) = if backup {
        let (script, files) = export_commands(storage, history_id, "net");
        (script, Some(files))
    } else {
        (String::new(), None)
    };
    let script = format!(
        r#"
{backup_script}
$ErrorActionPreference = 'Continue'
& netsh.exe int tcp set global autotuninglevel=normal | Out-Null
& netsh.exe int tcp set global rss=enabled | Out-Null
& netsh.exe int tcp set global timestamps=disabled | Out-Null
& netsh.exe int tcp set global ecncapability=default | Out-Null
& netsh.exe int tcp set global chimney=default | Out-Null
try {{
  Get-NetTCPSetting -SettingName InternetCustom -ErrorAction SilentlyContinue | Set-NetTCPSetting -AutoTuningLevelLocal Normal -ErrorAction SilentlyContinue
}} catch {{}}
& ipconfig.exe /flushdns | Out-Null
netsh.exe int tcp show global
"#
    );
    let started = Instant::now();
    let output = run_script(&script, true, 240)?;
    Ok((
        ToolResult::ok(
            "op.network_optimize",
            output,
            started.elapsed().as_millis() as u64,
        ),
        files.map(|files| RollbackAction::RegistryFiles {
            files,
            admin: true,
            reboot: true,
        }),
    ))
}

pub fn reset(
    storage: &Storage,
    mode: &str,
    backup: bool,
    history_id: &str,
) -> ApiResult<(ToolResult, Option<RollbackAction>)> {
    let (backup_script, files) = if backup && mode == "tcpip" {
        let (script, files) = export_commands(storage, history_id, "reset");
        (script, Some(files))
    } else {
        (String::new(), None)
    };
    let body = match mode {
        "winsock" => {
            r#"
& netsh.exe winsock reset
if ($LASTEXITCODE -ne 0) { throw 'Winsock sıfırlanamadı.' }
"#
        }
        "dns" => {
            r#"
try { Restart-Service -Name Dnscache -Force -ErrorAction Stop } catch { throw 'DNS istemci hizmeti yeniden başlatılamadı.' }
& ipconfig.exe /flushdns | Out-Null
"#
        }
        "tcpip" => {
            r#"
& netsh.exe int ip reset
& netsh.exe int ipv6 reset
& ipconfig.exe /flushdns | Out-Null
"#
        }
        _ => {
            return Err(ApiError::validation("Desteklenmeyen ağ sıfırlama türü."));
        }
    };
    let script = format!("{backup_script}\n{body}");
    let started = Instant::now();
    let output = run_script(&script, true, 300)?;
    let title = match mode {
        "dns" => "op.dns_restore",
        _ => "op.network_reset",
    };
    Ok((
        ToolResult::ok(title, output, started.elapsed().as_millis() as u64),
        files.map(|files| RollbackAction::RegistryFiles {
            files,
            admin: true,
            reboot: true,
        }),
    ))
}

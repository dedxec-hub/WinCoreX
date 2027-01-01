use crate::error::{ApiError, ApiResult};
use crate::powershell::{is_admin, run_script};
use crate::storage::{HistoryEntry, Storage};
use crate::system::extract_json;
use crate::types::ToolResult;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::time::Instant;

const EMYDPI_SERVICE_NAME: &str = "EMYDPIProxy";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmydpiService {
    pub name: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub pid: Option<u32>,
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Port443Kind {
    Free,
    Own,
    Foreign,
    OwnStale,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DpiConflict {
    pub id: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmydpiServicesResult {
    pub success: bool,
    pub services: Vec<String>,
    pub output: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct EmydpiStatus {
    pub installed: bool,
    pub service_name: String,
    pub service_state: String,
    pub service_running: bool,
    pub service_pid: Option<u32>,
    pub services: Vec<EmydpiService>,
    pub install_dir: String,
    pub port443_busy_by: Option<String>,
    pub port443_kind: Port443Kind,
    pub conflicts: Vec<DpiConflict>,
    pub is_admin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmydpiCheck {
    pub id: String,
    pub url: String,
    pub ok: bool,
    pub status: String,
    pub latency_ms: i64,
    #[serde(default)]
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Port443Listener {
    pid: Option<u32>,
    name: String,
    path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Port443Classification {
    kind: Port443Kind,
    busy_by: Option<String>,
    conflict: Option<DpiConflict>,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct RawService {
    #[serde(default)]
    name: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    pid: Option<u32>,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct RawListener {
    #[serde(default)]
    pid: Option<u32>,
    #[serde(default)]
    name: String,
    #[serde(default)]
    path: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct RawStatus {
    #[serde(default)]
    installed: bool,
    #[serde(default)]
    service: Option<RawService>,
    #[serde(default)]
    services: Option<Vec<RawService>>,
    #[serde(default)]
    listeners: Option<Vec<RawListener>>,
    #[serde(default)]
    install_dir: String,
    #[serde(default)]
    exe_present: bool,
    #[serde(default)]
    script_present: bool,
}

/// Fail-closed installed decision: the EMYDPIProxy service must exist, its
/// executable path must point at `%ProgramFiles%\EMYDPI\emy-service.exe`,
/// and both the service executable and `emydpi.ps1` must be present on disk.
/// Any missing signal means EMYDPI is treated as not installed.
fn emydpi_installed(
    svc_present: bool,
    service_path: &str,
    exe_present: bool,
    script_present: bool,
) -> bool {
    svc_present
        && exe_present
        && script_present
        && service_path
            .to_lowercase()
            .contains(r"\emydpi\emy-service.exe")
}

fn emydpi_service_running(installed: bool, service_state: &str) -> bool {
    installed && service_state.eq_ignore_ascii_case("Running")
}

fn log_path(storage: &Storage) -> ApiResult<std::path::PathBuf> {
    let dir = storage.data_dir().join("xecdi");
    fs::create_dir_all(&dir).map_err(|error| ApiError::io(error.to_string()))?;
    Ok(dir.join("emydpi.log"))
}

fn append_log(storage: &Storage, level: &str, message: &str) {
    let Ok(path) = log_path(storage) else {
        return;
    };
    let timestamp = crate::storage::now();
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "[{timestamp}] [{level}] {message}");
    }
}

pub fn log_failure(storage: &Storage, operation: &str, error: &ApiError) {
    let detail = error.detail.as_deref().unwrap_or("");
    append_log(
        storage,
        "ERROR",
        &format!(
            "{operation} başarısız: {} {} {}",
            error.code, error.message, detail
        ),
    );
}

fn require_consent(consent: bool) -> ApiResult<()> {
    if consent {
        Ok(())
    } else {
        Err(ApiError::new(
            "consent_required",
            "Bu işlem için kullanıcı onayı gerekli.",
        ))
    }
}

fn require_admin_or_consent(consent: bool, admin: bool) -> ApiResult<()> {
    if consent || admin {
        Ok(())
    } else {
        Err(ApiError::admin(
            "EMYDPI hizmet seçimini değiştirmek için yönetici izni veya kullanıcı onayı gerekli.",
        ))
    }
}

const EMYDPI_ALLOWED_SERVICES: [&str; 3] = ["Discord", "Roblox", "Wattpad"];

/// Validates service names against the fixed EMYDPI allow-list, removes
/// duplicates and returns them in deterministic Discord, Roblox, Wattpad order.
fn normalize_emydpi_services(services: &[String]) -> ApiResult<Vec<String>> {
    if services.is_empty() {
        return Err(ApiError::validation(
            "En az bir EMYDPI hizmeti seçilmelidir.",
        ));
    }
    let mut selected = [false; EMYDPI_ALLOWED_SERVICES.len()];
    for raw in services {
        let index = if raw.eq_ignore_ascii_case("Discord") {
            0
        } else if raw.eq_ignore_ascii_case("Roblox") {
            1
        } else if raw.eq_ignore_ascii_case("Wattpad") {
            2
        } else {
            return Err(ApiError::validation(format!(
                "Geçersiz EMYDPI hizmeti: {raw}"
            )));
        };
        selected[index] = true;
    }
    let ordered = EMYDPI_ALLOWED_SERVICES
        .iter()
        .zip(selected)
        .filter_map(|(name, is_selected)| is_selected.then_some((*name).to_string()))
        .collect::<Vec<_>>();
    if ordered.is_empty() {
        return Err(ApiError::validation(
            "En az bir EMYDPI hizmeti seçilmelidir.",
        ));
    }
    Ok(ordered)
}

/// Builds the fixed PowerShell template that invokes the installed EMYDPI
/// script with `-Action install -Services <validated list>`. The service list
/// is built only from canonical allow-listed names; no user text is embedded.
fn emydpi_selection_script(services: &[String]) -> ApiResult<String> {
    let ordered = normalize_emydpi_services(services)?;
    let csv = ordered.join(",");
    Ok(format!(
        r#"
$installDir = Join-Path $env:ProgramFiles 'EMYDPI'
$scriptPath = Join-Path $installDir 'emydpi.ps1'
if (-not (Test-Path -LiteralPath $scriptPath -PathType Leaf)) {{
  throw 'EMYDPI is not installed.'
}}
& powershell.exe -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $scriptPath -Action install -Services '{csv}' -NoPrompt -NoAppRestart
if ($LASTEXITCODE -ne 0) {{
  throw "EMYDPI service selection failed (exit code $LASTEXITCODE)."
}}
Write-Output 'EMYDPI services applied: {csv}'
"#
    ))
}

fn default_install_dir() -> String {
    std::env::var("ProgramFiles")
        .map(|base| format!("{}\\EMYDPI", base.trim_end_matches('\\')))
        .unwrap_or_else(|_| r"C:\Program Files\EMYDPI".to_string())
}

fn extract_executable_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            return Some(rest[..end].to_string());
        }
        return Some(rest.to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some(index) = lower.find(".exe") {
        return Some(trimmed[..index + 4].to_string());
    }
    Some(
        trimmed
            .split_whitespace()
            .next()
            .unwrap_or(trimmed)
            .to_string(),
    )
}

fn normalize_path(value: &str) -> String {
    let trimmed = value.trim().trim_matches('"').trim();
    let without_prefix = trimmed.strip_prefix(r"\\?\").unwrap_or(trimmed);
    without_prefix
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

fn same_executable(listener_path: &str, service_path: &str) -> bool {
    if listener_path.trim().is_empty() || service_path.trim().is_empty() {
        return false;
    }
    let listener = normalize_path(listener_path);
    let Some(service) = extract_executable_path(service_path) else {
        return false;
    };
    !listener.is_empty() && listener == normalize_path(&service)
}

fn describe_listener(listener: &Port443Listener) -> String {
    let name = listener.name.trim();
    let pid = listener.pid;
    if !name.is_empty() {
        return match pid {
            Some(pid) => format!("{name} (PID {pid})"),
            None => name.to_string(),
        };
    }
    if let Some(pid) = pid {
        return format!("PID {pid}");
    }
    listener
        .path
        .as_deref()
        .filter(|path| !path.trim().is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| "unknown".to_string())
}

fn classify_port443(
    service_state: &str,
    service_pid: Option<u32>,
    service_path: Option<&str>,
    listeners: &[Port443Listener],
) -> Port443Classification {
    if listeners.is_empty() {
        return Port443Classification {
            kind: Port443Kind::Free,
            busy_by: None,
            conflict: None,
        };
    }

    let service_pid = service_pid.filter(|pid| *pid > 0);
    let service_exe = service_path.and_then(extract_executable_path);
    let is_own = |listener: &Port443Listener| {
        let pid_match = listener.pid.is_some() && listener.pid == service_pid;
        let path_match = match (
            listener.path.as_deref().filter(|path| !path.trim().is_empty()),
            service_exe.as_deref(),
        ) {
            (Some(listener_path), Some(service_exe)) => {
                same_executable(listener_path, service_exe)
            }
            _ => false,
        };
        pid_match || path_match
    };

    if let Some(foreign) = listeners.iter().find(|listener| !is_own(listener)) {
        let busy_by = describe_listener(foreign);
        let conflict = DpiConflict {
            id: "port443_foreign".to_string(),
            detail: format!(
                "443 portu başka bir işlem tarafından kullanılıyor: {busy_by}"
            ),
        };
        return Port443Classification {
            kind: Port443Kind::Foreign,
            busy_by: Some(busy_by),
            conflict: Some(conflict),
        };
    }

    let busy_by = Some(describe_listener(&listeners[0]));
    if service_state.trim().eq_ignore_ascii_case("Stopped") {
        Port443Classification {
            kind: Port443Kind::OwnStale,
            busy_by,
            conflict: None,
        }
    } else {
        Port443Classification {
            kind: Port443Kind::Own,
            busy_by,
            conflict: None,
        }
    }
}

fn raw_status() -> ApiResult<RawStatus> {
    let script = r#"
$installDir = Join-Path $env:ProgramFiles 'EMYDPI'
$serviceName = 'EMYDPIProxy'
$exePath = Join-Path $installDir 'emy-service.exe'
$svc = Get-CimInstance Win32_Service -Filter "Name='$serviceName'" -ErrorAction SilentlyContinue
$all = @(Get-CimInstance Win32_Service -ErrorAction SilentlyContinue | Where-Object {
  $_.Name -eq $serviceName -or ($_.PathName -and $_.PathName -like '*\EMYDPI\*')
})
$serviceList = @()
foreach ($item in $all) {
  $serviceList += [pscustomobject]@{
    name=[string]$item.Name
    state=[string]$item.State
    start_mode=[string]$item.StartMode
    path=[string]$item.PathName
    pid=[int]$item.ProcessId
  }
}
$listeners = @()
$connections = @()
try {
  $connections = @(Get-NetTCPConnection -LocalPort 443 -State Listen -ErrorAction Stop)
} catch {
  $connections = @()
}
foreach ($conn in $connections) {
  $ownerPid = [int]$conn.OwningProcess
  $proc = Get-CimInstance Win32_Process -Filter "ProcessId=$ownerPid" -ErrorAction SilentlyContinue
  $procName = ''
  $procPath = ''
  if ($proc) {
    $procName = [string]$proc.Name
    $procPath = [string]$proc.ExecutablePath
  }
  $listeners += [pscustomobject]@{
    pid=$ownerPid
    name=$procName
    path=$procPath
  }
}
$service = $null
if ($svc) {
  $service = [pscustomobject]@{
    name=[string]$svc.Name
    state=[string]$svc.State
    start_mode=[string]$svc.StartMode
    path=[string]$svc.PathName
    pid=[int]$svc.ProcessId
  }
}
$scriptPath = Join-Path $installDir 'emydpi.ps1'
[pscustomobject]@{
  service=$service
  services=@($serviceList)
  listeners=@($listeners)
  install_dir=[string]$installDir
  exe_present=[bool](Test-Path -LiteralPath $exePath -PathType Leaf)
  script_present=[bool](Test-Path -LiteralPath $scriptPath -PathType Leaf)
} | ConvertTo-Json -Depth 6 -Compress
"#;
    let output = run_script(script, false, 35)?;
    let json = extract_json(&output)?;
    serde_json::from_str::<RawStatus>(&json).map_err(|error| {
        ApiError::new("parse_error", "EMYDPI durumu okunamadı.")
            .with_detail(error.to_string())
    })
}

pub fn emydpi_status(_storage: &Storage) -> ApiResult<EmydpiStatus> {
    let raw = raw_status()?;
    let raw_service = raw.service.as_ref();
    let service_state = raw_service
        .map(|service| service.state.clone())
        .filter(|state| !state.trim().is_empty())
        .unwrap_or_else(|| "NotInstalled".to_string());
    let service_path = raw_service
        .map(|service| service.path.clone())
        .unwrap_or_default();
    let installed = emydpi_installed(
        raw_service.is_some(),
        &service_path,
        raw.exe_present,
        raw.script_present,
    );
    let service_running = emydpi_service_running(installed, &service_state);
    let service_pid = if installed {
        raw_service.and_then(|service| service.pid).filter(|pid| *pid > 0)
    } else {
        None
    };
    let reported_state = if installed {
        service_state.clone()
    } else {
        "NotInstalled".to_string()
    };
    let listeners = raw
        .listeners
        .unwrap_or_default()
        .into_iter()
        .map(|listener| Port443Listener {
            pid: listener.pid.filter(|pid| *pid > 0),
            name: listener.name,
            path: listener.path.filter(|path| !path.trim().is_empty()),
        })
        .collect::<Vec<_>>();
    let classification_pid = raw_service
        .and_then(|service| service.pid)
        .filter(|pid| *pid > 0);
    let classification = classify_port443(
        &service_state,
        classification_pid,
        Some(service_path.as_str()),
        &listeners,
    );
    let mut conflicts = Vec::new();
    if let Some(conflict) = classification.conflict {
        conflicts.push(conflict);
    }
    let services = raw
        .services
        .unwrap_or_default()
        .into_iter()
        .map(|service| EmydpiService {
            name: service.name,
            state: service.state,
            pid: service.pid.filter(|pid| *pid > 0),
            path: if service.path.trim().is_empty() {
                None
            } else {
                Some(service.path)
            },
        })
        .collect();
    let install_dir = if raw.install_dir.trim().is_empty() {
        default_install_dir()
    } else {
        raw.install_dir
    };
    Ok(EmydpiStatus {
        installed,
        service_name: EMYDPI_SERVICE_NAME.to_string(),
        service_state: reported_state,
        service_running,
        service_pid,
        services,
        install_dir,
        port443_busy_by: classification.busy_by,
        port443_kind: classification.kind,
        conflicts,
        is_admin: is_admin(),
    })
}

pub fn emydpi_start(
    storage: &Storage,
    consent: bool,
    services: &[String],
) -> ApiResult<ToolResult> {
    require_consent(consent)?;
    let ordered = normalize_emydpi_services(services)?;
    let started = Instant::now();
    let script = emydpi_selection_script(&ordered)?;
    let output = run_script(&script, true, 180)?;
    let duration = started.elapsed().as_millis() as u64;
    append_log(
        storage,
        "INFO",
        &format!("start ({}): {}", ordered.join(","), output.trim()),
    );
    let entry = HistoryEntry::new(
        "op.xecdi_start",
        "xecdi",
        &format!("EMYDPI service start ({})", ordered.join(",")),
        "safe",
    );
    let _ = storage.record(entry, None);
    Ok(ToolResult::ok("emydpi.enable", output, duration))
}

pub fn emydpi_stop(storage: &Storage, consent: bool) -> ApiResult<ToolResult> {
    require_consent(consent)?;
    let started = Instant::now();
    let script = r#"
$serviceName = 'EMYDPIProxy'
$svc = Get-Service -Name $serviceName -ErrorAction Stop
if ($svc.Status -eq 'Stopped') {
  Write-Output 'EMYDPIProxy zaten durdurulmuş.'
} else {
  Stop-Service -Name $serviceName -Force -ErrorAction Stop
  $svc.WaitForStatus('Stopped', [TimeSpan]::FromSeconds(20))
  Write-Output 'EMYDPIProxy durduruldu.'
}
"#;
    let output = run_script(script, true, 60)?;
    let duration = started.elapsed().as_millis() as u64;
    append_log(storage, "INFO", &format!("stop: {}", output.trim()));
    let entry = HistoryEntry::new("op.xecdi_stop", "xecdi", "EMYDPI service stop", "safe");
    let _ = storage.record(entry, None);
    Ok(ToolResult::ok("emydpi.disable", output, duration))
}

pub fn emydpi_restart(
    storage: &Storage,
    consent: bool,
    services: &[String],
) -> ApiResult<ToolResult> {
    require_consent(consent)?;
    let ordered = normalize_emydpi_services(services)?;
    let started = Instant::now();
    let script = emydpi_selection_script(&ordered)?;
    let output = run_script(&script, true, 180)?;
    let duration = started.elapsed().as_millis() as u64;
    append_log(
        storage,
        "INFO",
        &format!("restart ({}): {}", ordered.join(","), output.trim()),
    );
    let entry = HistoryEntry::new(
        "op.xecdi_restart",
        "xecdi",
        &format!("EMYDPI service restart ({})", ordered.join(",")),
        "safe",
    );
    let _ = storage.record(entry, None);
    Ok(ToolResult::ok("emydpi.restart", output, duration))
}

pub fn emydpi_set_services(
    storage: &Storage,
    consent: bool,
    services: &[String],
) -> ApiResult<EmydpiServicesResult> {
    let ordered = normalize_emydpi_services(services)?;
    require_admin_or_consent(consent, is_admin())?;
    let started = Instant::now();
    let script = emydpi_selection_script(&ordered)?;
    let output = run_script(&script, true, 180)?;
    let duration = started.elapsed().as_millis() as u64;
    append_log(
        storage,
        "INFO",
        &format!(
            "set_services ({}): {} ms · {}",
            ordered.join(","),
            duration,
            output.trim()
        ),
    );
    let entry = HistoryEntry::new(
        "op.xecdi_services",
        "xecdi",
        &format!("EMYDPI services set ({})", ordered.join(",")),
        "safe",
    );
    let _ = storage.record(entry, None);
    Ok(EmydpiServicesResult {
        success: true,
        services: ordered,
        output,
    })
}

pub fn emydpi_connectivity(storage: &Storage) -> ApiResult<Vec<EmydpiCheck>> {
    let script = r#"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$targets = @(
  @{ id='general'; url='https://www.google.com/generate_204' },
  @{ id='discord'; url='https://discord.com/api/v10/gateway' },
  @{ id='roblox'; url='https://www.roblox.com/' },
  @{ id='wattpad'; url='https://www.wattpad.com/' }
)
$results = @()
foreach ($target in $targets) {
  $watch = [Diagnostics.Stopwatch]::StartNew()
  $ok = $false
  $status = 'unreachable'
  $detail = ''
  try {
    $response = Invoke-WebRequest -Uri $target.url -UseBasicParsing -TimeoutSec 10 -MaximumRedirection 3
    $code = [int]$response.StatusCode
    $ok = $code -ge 200 -and $code -lt 500
    $status = "HTTP $code"
  } catch {
    $response = $_.Exception.Response
    if ($response) {
      $code = [int]$response.StatusCode
      $ok = $code -gt 0 -and $code -lt 500
      $status = "HTTP $code"
    }
    $detail = $_.Exception.Message
  }
  $watch.Stop()
  $results += [pscustomobject]@{
    id=[string]$target.id
    url=[string]$target.url
    ok=[bool]$ok
    status=[string]$status
    latency_ms=[int64]$watch.ElapsedMilliseconds
    detail=[string]$detail
  }
}
@($results) | ConvertTo-Json -Compress
"#;
    let output = run_script(script, false, 70)?;
    let json = extract_json(&output)?;
    let results = serde_json::from_str::<Vec<EmydpiCheck>>(&json).map_err(|error| {
        ApiError::new("parse_error", "Bağlantı testi sonucu okunamadı.")
            .with_detail(error.to_string())
    })?;
    append_log(
        storage,
        "INFO",
        &format!(
            "connectivity: {}",
            results
                .iter()
                .map(|item| format!("{}={}({})", item.id, item.status, item.latency_ms))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    );
    let entry = HistoryEntry::new(
        "op.xecdi_connectivity",
        "xecdi",
        "EMYDPI connectivity checks",
        "safe",
    );
    let _ = storage.record(entry, None);
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EMY_SERVICE_PATHNAME: &str =
        r#""C:\Program Files\EMYDPI\emy-service.exe" --service"#;
    const EMY_EXE: &str = r"C:\Program Files\EMYDPI\emy-service.exe";

    fn listener(pid: u32, name: &str, path: &str) -> Port443Listener {
        Port443Listener {
            pid: Some(pid),
            name: name.to_string(),
            path: Some(path.to_string()),
        }
    }

    #[test]
    fn classifier_free_when_no_listener() {
        let result = classify_port443("Running", Some(1234), Some(EMY_SERVICE_PATHNAME), &[]);
        assert_eq!(result.kind, Port443Kind::Free);
        assert!(result.busy_by.is_none());
        assert!(result.conflict.is_none());
    }

    #[test]
    fn classifier_own_when_listener_pid_matches_running_service() {
        let result = classify_port443(
            "Running",
            Some(1234),
            Some(EMY_SERVICE_PATHNAME),
            &[listener(1234, "emy-service.exe", EMY_EXE)],
        );
        assert_eq!(result.kind, Port443Kind::Own);
        assert!(result.conflict.is_none());
        assert!(result
            .busy_by
            .as_deref()
            .is_some_and(|value| value.contains("PID 1234")));
    }

    #[test]
    fn classifier_own_when_listener_path_matches_service_executable() {
        let result = classify_port443(
            "Running",
            Some(1234),
            Some(EMY_SERVICE_PATHNAME),
            &[listener(9999, "emy-service.exe", EMY_EXE)],
        );
        assert_eq!(result.kind, Port443Kind::Own);
        assert!(result.conflict.is_none());
    }

    #[test]
    fn classifier_foreign_when_stopped_service_has_foreign_listener() {
        let result = classify_port443(
            "Stopped",
            None,
            Some(EMY_SERVICE_PATHNAME),
            &[listener(5000, "nginx.exe", r"C:\nginx\nginx.exe")],
        );
        assert_eq!(result.kind, Port443Kind::Foreign);
        assert!(result.conflict.is_some());
        assert!(result
            .busy_by
            .as_deref()
            .is_some_and(|value| value.contains("nginx.exe")));
    }

    #[test]
    fn classifier_foreign_when_running_service_has_foreign_listener() {
        let result = classify_port443(
            "Running",
            Some(1234),
            Some(EMY_SERVICE_PATHNAME),
            &[listener(5000, "nginx.exe", r"C:\nginx\nginx.exe")],
        );
        assert_eq!(result.kind, Port443Kind::Foreign);
        assert!(result.conflict.is_some());
    }

    #[test]
    fn classifier_foreign_for_wrong_path_emy_service() {
        let result = classify_port443(
            "Running",
            Some(1234),
            Some(EMY_SERVICE_PATHNAME),
            &[listener(4321, "emy-service.exe", r"C:\Temp\emy-service.exe")],
        );
        assert_eq!(result.kind, Port443Kind::Foreign);
        assert!(result.conflict.is_some());
    }

    #[test]
    fn classifier_own_stale_when_stopped_service_retains_own_listener() {
        let result = classify_port443(
            "Stopped",
            None,
            Some(EMY_SERVICE_PATHNAME),
            &[listener(1234, "emy-service.exe", EMY_EXE)],
        );
        assert_eq!(result.kind, Port443Kind::OwnStale);
        assert!(result.conflict.is_none());
    }

    #[test]
    fn classifier_own_without_warning_for_pending_service_states() {
        for state in ["StartPending", "StopPending", "PausePending"] {
            let result = classify_port443(
                state,
                Some(1234),
                Some(EMY_SERVICE_PATHNAME),
                &[listener(1234, "emy-service.exe", EMY_EXE)],
            );
            assert_eq!(result.kind, Port443Kind::Own, "state={state}");
            assert!(result.conflict.is_none(), "state={state}");
        }
    }

    #[test]
    fn classifier_foreign_for_mixed_own_and_foreign_listeners() {
        let result = classify_port443(
            "Running",
            Some(1234),
            Some(EMY_SERVICE_PATHNAME),
            &[
                listener(1234, "emy-service.exe", EMY_EXE),
                listener(5000, "nginx.exe", r"C:\nginx\nginx.exe"),
            ],
        );
        assert_eq!(result.kind, Port443Kind::Foreign);
        assert!(result.conflict.is_some());
        assert!(result
            .busy_by
            .as_deref()
            .is_some_and(|value| value.contains("nginx.exe")));
    }

    #[test]
    fn port443_kind_serializes_snake_case() {
        assert_eq!(
            serde_json::to_string(&Port443Kind::Free).unwrap(),
            "\"free\""
        );
        assert_eq!(
            serde_json::to_string(&Port443Kind::Own).unwrap(),
            "\"own\""
        );
        assert_eq!(
            serde_json::to_string(&Port443Kind::Foreign).unwrap(),
            "\"foreign\""
        );
        assert_eq!(
            serde_json::to_string(&Port443Kind::OwnStale).unwrap(),
            "\"own_stale\""
        );
    }

    fn services(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_string()).collect()
    }

    #[test]
    fn emydpi_services_accept_only_allowed_names() {
        for valid in ["Discord", "Roblox", "Wattpad", "discord", "ROBLOX"] {
            assert!(
                normalize_emydpi_services(&services(&[valid])).is_ok(),
                "valid service was rejected: {valid}"
            );
        }
        for invalid in [
            "UnknownDPITool",
            "SampleDPI",
            "Discord,Roblox",
            "Discord; Remove-Item",
            "Discord' ; whoami",
            "",
        ] {
            assert!(
                normalize_emydpi_services(&services(&[invalid])).is_err(),
                "invalid service was accepted: {invalid}"
            );
        }
    }

    #[test]
    fn emydpi_services_are_deduplicated_and_deterministically_ordered() {
        let normalized = normalize_emydpi_services(&services(&[
            "wattpad", "Discord", "Roblox", "discord", "Wattpad",
        ]))
        .expect("allowed services should normalize");
        assert_eq!(normalized, services(&["Discord", "Roblox", "Wattpad"]));
        let single = normalize_emydpi_services(&services(&["roblox", "Roblox"]))
            .expect("duplicate should deduplicate");
        assert_eq!(single, services(&["Roblox"]));
    }

    #[test]
    fn emydpi_services_empty_list_is_rejected_before_script() {
        let error = normalize_emydpi_services(&[]).expect_err("empty list must fail");
        assert_eq!(error.code, "invalid_input");
        let script_error = emydpi_selection_script(&[]).expect_err("empty list must not build script");
        assert_eq!(script_error.code, "invalid_input");
    }

    #[test]
    fn emydpi_services_unknown_name_fails_closed_without_powershell() {
        let error = emydpi_selection_script(&services(&["Discord", "UnknownService"]))
            .expect_err("unknown service must fail before PowerShell");
        assert_eq!(error.code, "invalid_input");
        assert!(error.message.contains("UnknownService"));
    }

    #[test]
    fn emydpi_services_require_admin_or_consent() {
        assert!(require_admin_or_consent(false, false).is_err());
        assert!(require_admin_or_consent(true, false).is_ok());
        assert!(require_admin_or_consent(false, true).is_ok());
        assert!(require_consent(false).is_err());
        assert!(require_consent(true).is_ok());
    }

    #[test]
    fn emydpi_selection_template_uses_validated_install_services_forwarding() {
        let script = emydpi_selection_script(&services(&["wattpad", "Discord"]))
            .expect("script should be generated");
        assert!(script.contains("Join-Path $env:ProgramFiles 'EMYDPI'"));
        assert!(script.contains("emydpi.ps1"));
        assert!(script.contains("-Action install"));
        assert!(script.contains("-Services 'Discord,Wattpad'"));
        assert!(script.contains("-NoPrompt"));
        assert!(script.contains("-NoAppRestart"));
        assert!(script.contains("Test-Path -LiteralPath $scriptPath"));
        assert!(script.contains("throw 'EMYDPI is not installed.'"));
        assert!(script.contains("if ($LASTEXITCODE -ne 0)"));
        assert!(!script.contains("EMYDPI.bat"));
    }

    const EMY_EXE_PATH: &str = r"C:\Program Files\EMYDPI\emy-service.exe";
    const FOREIGN_EXE_PATH: &str = r"C:\Tools\some-service.exe";

    #[test]
    fn emydpi_installed_requires_service_and_matching_path() {
        assert!(emydpi_installed(true, EMY_EXE_PATH, true, true));
        assert!(!emydpi_installed(false, EMY_EXE_PATH, true, true));
        assert!(!emydpi_installed(true, FOREIGN_EXE_PATH, true, true));
        assert!(!emydpi_installed(true, "", true, true));
        // Quoted service path with trailing arguments still matches.
        assert!(emydpi_installed(
            true,
            r#""C:\Program Files\EMYDPI\emy-service.exe" --flag"#,
            true,
            true
        ));
        // Case-insensitive match.
        assert!(emydpi_installed(
            true,
            r"C:\PROGRAM FILES\emydpi\EMY-SERVICE.EXE",
            true,
            true
        ));
    }

    #[test]
    fn emydpi_installed_false_when_exe_or_script_missing() {
        assert!(!emydpi_installed(true, EMY_EXE_PATH, false, true));
        assert!(!emydpi_installed(true, EMY_EXE_PATH, true, false));
        assert!(!emydpi_installed(true, EMY_EXE_PATH, false, false));
        assert!(!emydpi_installed(false, FOREIGN_EXE_PATH, false, false));
    }

    #[test]
    fn emydpi_installed_true_only_with_all_signals() {
        let cases = [
            (true, EMY_EXE_PATH, true, true, true),
            (true, EMY_EXE_PATH, true, false, false),
            (true, EMY_EXE_PATH, false, true, false),
            (false, EMY_EXE_PATH, true, true, false),
            (true, FOREIGN_EXE_PATH, true, true, false),
        ];
        for (svc, path, exe, script, expected) in cases {
            assert_eq!(
                emydpi_installed(svc, path, exe, script),
                expected,
                "svc={svc} path={path} exe={exe} script={script}"
            );
        }
    }

    #[test]
    fn emydpi_service_running_is_gated_by_installed() {
        assert!(emydpi_service_running(true, "Running"));
        assert!(!emydpi_service_running(false, "Running"));
        assert!(!emydpi_service_running(true, "Stopped"));
        assert!(!emydpi_service_running(false, "Stopped"));
        assert!(!emydpi_service_running(true, "NotInstalled"));
    }
}

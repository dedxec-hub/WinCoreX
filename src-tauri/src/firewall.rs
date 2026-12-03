use crate::error::{ApiError, ApiResult};
use crate::powershell::{quote_ps, run_script};
use crate::storage::{RollbackAction, Storage};
use crate::system::extract_json;
use crate::types::ToolResult;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Instant;

#[derive(Debug, Clone, Serialize)]
pub struct FirewallProfile {
    pub name: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct FirewallStatus {
    pub domain: bool,
    pub private: bool,
    pub public: bool,
    pub profiles: Vec<FirewallProfile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirewallRule {
    pub name: String,
    pub direction: String,
    pub action: String,
    pub protocol: String,
    pub local_port: String,
    pub enabled: bool,
    pub profile: String,
}

pub fn status() -> ApiResult<FirewallStatus> {
    let script = r#"
$profiles = @(Get-NetFirewallProfile -ErrorAction Stop)
$result = @()
foreach ($profile in $profiles) {
  $result += [pscustomobject]@{
    name = $profile.Name.ToString()
    enabled = ($profile.Enabled.ToString() -eq 'True')
  }
}
$domain = $false; $private = $false; $public = $false
foreach ($item in $result) {
  if ($item.name -eq 'Domain') { $domain = $item.enabled }
  if ($item.name -eq 'Private') { $private = $item.enabled }
  if ($item.name -eq 'Public') { $public = $item.enabled }
}
[pscustomobject]@{ domain = $domain; private = $private; public = $public; profiles = $result } | ConvertTo-Json -Depth 4 -Compress
"#;
    let output = run_script(script, false, 60)?;
    let json = extract_json(&output)?;
    let value: Value = serde_json::from_str(&json).map_err(|error| {
        ApiError::new("parse_error", "Güvenlik duvarı durumu okunamadı.")
            .with_detail(error.to_string())
    })?;
    let profiles = value
        .get("profiles")
        .and_then(|item| item.as_array())
        .map(|items| {
            items
                .iter()
                .map(|item| FirewallProfile {
                    name: item
                        .get("name")
                        .and_then(|value| value.as_str())
                        .unwrap_or("")
                        .to_string(),
                    enabled: item
                        .get("enabled")
                        .and_then(|value| value.as_bool())
                        .unwrap_or(false),
                })
                .filter(|item| !item.name.is_empty())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Ok(FirewallStatus {
        domain: value
            .get("domain")
            .and_then(|item| item.as_bool())
            .unwrap_or(false),
        private: value
            .get("private")
            .and_then(|item| item.as_bool())
            .unwrap_or(false),
        public: value
            .get("public")
            .and_then(|item| item.as_bool())
            .unwrap_or(false),
        profiles,
    })
}

pub fn rules() -> ApiResult<Vec<FirewallRule>> {
    let script = r#"
$items = @(Get-NetFirewallRule -Group 'WinCore X' -ErrorAction SilentlyContinue | Select-Object -First 180)
$result = @()
foreach ($rule in $items) {
  $port = $null
  try { $port = $rule | Get-NetFirewallPortFilter -ErrorAction SilentlyContinue } catch {}
  $protocol = 'Any'
  if ($port -and $port.Protocol) { $protocol = $port.Protocol.ToString() }
  $localPort = 'Any'
  if ($port -and $port.LocalPort) {
    $values = @($port.LocalPort)
    if ($values.Count -gt 0) { $localPort = ($values -join ',') }
  }
  $result += [pscustomobject]@{
    name = $rule.DisplayName
    direction = $rule.Direction.ToString()
    action = $rule.Action.ToString()
    protocol = $protocol
    local_port = $localPort
    enabled = ($rule.Enabled.ToString() -eq 'True')
    profile = $rule.Profile.ToString()
  }
}
if ($result.Count -eq 0) { '[]' } else { $result | ConvertTo-Json -Depth 4 -Compress }
"#;
    let output = run_script(script, false, 120)?;
    let json = extract_json(&output)?;
    let value: Value = serde_json::from_str(&json).map_err(|error| {
        ApiError::new("parse_error", "Güvenlik duvarı kuralları okunamadı.")
            .with_detail(error.to_string())
    })?;
    let items: Vec<&Value> = match &value {
        Value::Array(values) => values.iter().collect(),
        Value::Object(_) => vec![&value],
        _ => Vec::new(),
    };
    Ok(items
        .into_iter()
        .map(|item| FirewallRule {
            name: item
                .get("name")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string(),
            direction: item
                .get("direction")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string(),
            action: item
                .get("action")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string(),
            protocol: item
                .get("protocol")
                .and_then(|value| value.as_str())
                .unwrap_or("Any")
                .to_string(),
            local_port: item
                .get("local_port")
                .and_then(|value| value.as_str())
                .unwrap_or("Any")
                .to_string(),
            enabled: item
                .get("enabled")
                .and_then(|value| value.as_bool())
                .unwrap_or(false),
            profile: item
                .get("profile")
                .and_then(|value| value.as_str())
                .unwrap_or("Any")
                .to_string(),
        })
        .filter(|item| !item.name.is_empty())
        .collect())
}

fn backup_script(storage: &Storage, id: &str, backup: bool) -> (String, Option<String>) {
    if !backup {
        return (String::new(), None);
    }
    let path = storage.backup_file(id, "wfw");
    let script = format!(
        "$backupPath = {}\n& netsh.exe advfirewall export $backupPath\nif ($LASTEXITCODE -ne 0) {{ throw 'Güvenlik duvarı yedeği oluşturulamadı.' }}\n",
        quote_ps(&path.to_string_lossy())
    );
    (script, Some(path.to_string_lossy().to_string()))
}

pub fn set_profile(
    storage: &Storage,
    profile: &str,
    enabled: bool,
    backup: bool,
    history_id: &str,
) -> ApiResult<(ToolResult, Option<RollbackAction>, Vec<String>)> {
    let profile = match profile {
        "Domain" => "Domain",
        "Private" => "Private",
        "Public" => "Public",
        _ => return Err(ApiError::validation("Geçersiz güvenlik duvarı profili.")),
    };
    let (backup_command, backup_file) = backup_script(storage, history_id, backup);
    let script = format!(
        "{backup_command}\nSet-NetFirewallProfile -Profile {profile} -Enabled ${enabled} -ErrorAction Stop\n",
        backup_command = backup_command,
        profile = profile,
        enabled = if enabled { "true" } else { "false" }
    );
    let started = Instant::now();
    let output = run_script(&script, true, 120)?;
    Ok((
        ToolResult::ok("op.firewall", output, started.elapsed().as_millis() as u64),
        backup_file.map(|file| RollbackAction::FirewallConfig { file }),
        vec![format!("profile={profile}"), format!("enabled={enabled}")],
    ))
}

pub fn reset(
    storage: &Storage,
    backup: bool,
    history_id: &str,
) -> ApiResult<(ToolResult, Option<RollbackAction>, Vec<String>)> {
    let (backup_command, backup_file) = backup_script(storage, history_id, backup);
    let script = format!(
        "{backup_command}\n& netsh.exe advfirewall reset\nif ($LASTEXITCODE -ne 0) {{ throw 'Güvenlik duvarı sıfırlanamadı.' }}\n"
    );
    let started = Instant::now();
    let output = run_script(&script, true, 180)?;
    Ok((
        ToolResult::ok(
            "op.firewall_reset",
            output,
            started.elapsed().as_millis() as u64,
        ),
        backup_file.map(|file| RollbackAction::FirewallConfig { file }),
        vec!["profiles=all".to_string()],
    ))
}

fn valid_rule_name(name: &str) -> bool {
    let trimmed = name.trim();
    trimmed.chars().count() >= 2
        && trimmed.chars().count() <= 80
        && !trimmed.chars().any(|value| value.is_control())
}

fn valid_port_spec(spec: &str) -> bool {
    if spec.is_empty() || spec.len() > 120 {
        return false;
    }
    spec.split(',').all(|part| {
        let mut bounds = part.split('-');
        let Some(start) = bounds.next() else {
            return false;
        };
        let Ok(start) = start.parse::<u32>() else {
            return false;
        };
        if start > 65535 {
            return false;
        }
        match bounds.next() {
            None => bounds.next().is_none(),
            Some(end) => {
                let Ok(end) = end.parse::<u32>() else {
                    return false;
                };
                end <= 65535 && end >= start && bounds.next().is_none()
            }
        }
    })
}

pub fn add_rule(
    storage: &Storage,
    name: &str,
    direction: &str,
    action: &str,
    protocol: &str,
    port: &str,
    backup: bool,
    history_id: &str,
) -> ApiResult<(ToolResult, Option<RollbackAction>, Vec<String>)> {
    let name = name.trim();
    if !valid_rule_name(name) {
        return Err(ApiError::validation(
            "Kural adı 2-80 karakter arasında olmalı ve kontrol karakteri içermemeli.",
        ));
    }
    if !valid_port_spec(port) {
        return Err(ApiError::validation(
            "Geçersiz bağlantı noktası. 1-65535 aralığı veya virgülle ayrılmış liste kullanın.",
        ));
    }
    let direction = match direction {
        "in" => "Inbound",
        "out" => "Outbound",
        _ => return Err(ApiError::validation("Geçersiz kural yönü.")),
    };
    let action = match action {
        "allow" => "Allow",
        "block" => "Block",
        _ => return Err(ApiError::validation("Geçersiz kural eylemi.")),
    };
    let protocol = match protocol {
        "tcp" => "TCP",
        "udp" => "UDP",
        _ => return Err(ApiError::validation("Geçersiz protokol.")),
    };
    let (backup_command, backup_file) = backup_script(storage, history_id, backup);
    let script = format!(
        "{backup_command}\nNew-NetFirewallRule -DisplayName {name} -Group 'WinCore X' -Direction {direction} -Action {action} -Protocol {protocol} -LocalPort {port} -Profile Any -Enabled True -ErrorAction Stop | Out-Null\n",
        backup_command = backup_command,
        name = quote_ps(name),
        direction = direction,
        action = action,
        protocol = protocol,
        port = quote_ps(port)
    );
    let started = Instant::now();
    let output = run_script(&script, true, 120)?;
    Ok((
        ToolResult::ok(
            "op.firewall_rule",
            output,
            started.elapsed().as_millis() as u64,
        ),
        backup_file.map(|file| RollbackAction::FirewallConfig { file }),
        vec![
            format!("rule={name}"),
            format!("{direction}/{protocol}/{port}/{action}"),
        ],
    ))
}

pub fn remove_rule(
    storage: &Storage,
    name: &str,
    backup: bool,
    history_id: &str,
) -> ApiResult<(ToolResult, Option<RollbackAction>, Vec<String>)> {
    let name = name.trim();
    if !valid_rule_name(name) {
        return Err(ApiError::validation("Geçersiz kural adı."));
    }
    let (backup_command, backup_file) = backup_script(storage, history_id, backup);
    let script = format!(
        "{backup_command}\n$existing = @(Get-NetFirewallRule -Group 'WinCore X' -DisplayName {name} -ErrorAction SilentlyContinue)\nif ($existing.Count -eq 0) {{ throw 'WinCore X tarafından oluşturulmuş bir kural bulunamadı.' }}\n$existing | Remove-NetFirewallRule -ErrorAction Stop\n",
        backup_command = backup_command,
        name = quote_ps(name)
    );
    let started = Instant::now();
    let output = run_script(&script, true, 120)?;
    Ok((
        ToolResult::ok(
            "op.firewall_rule",
            output,
            started.elapsed().as_millis() as u64,
        ),
        backup_file.map(|file| RollbackAction::FirewallConfig { file }),
        vec![format!("removed={name}")],
    ))
}

use crate::error::{ApiError, ApiResult};
use crate::powershell::{quote_ps, run_script};
use crate::storage::{now, DnsAdapterBackup, HistoryEntry, RollbackAction, Storage};
use crate::system::extract_json;
use crate::types::ToolResult;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsInterface {
    pub name: String,
    pub description: String,
    pub dns: Vec<String>,
    pub dhcp: bool,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsInfo {
    pub interfaces: Vec<DnsInterface>,
    pub active_servers: Vec<String>,
}

pub fn info() -> ApiResult<DnsInfo> {
    let script = r#"
$adapters = @(Get-NetAdapter -ErrorAction SilentlyContinue | Where-Object { $_.Status -eq 'Up' -and $_.InterfaceDescription -notmatch 'Loopback' -and -not $_.Virtual })
if ($adapters.Count -eq 0) {
  $adapters = @(Get-NetAdapter -ErrorAction SilentlyContinue | Where-Object { $_.Status -eq 'Up' -and $_.InterfaceDescription -notmatch 'Loopback' })
}
$dhcpMap = @{}
Get-NetIPInterface -AddressFamily IPv4 -ErrorAction SilentlyContinue | ForEach-Object { $dhcpMap[$_.InterfaceAlias] = ($_.Dhcp -eq 'Enabled') }
$dnsRecords = @(Get-DnsClientServerAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue)
$result = @()
foreach ($adapter in $adapters) {
  $servers = @()
  $record = $dnsRecords | Where-Object { $_.InterfaceAlias -eq $adapter.Name } | Select-Object -First 1
  if ($record) {
    $servers = @($record.ServerAddresses | Where-Object { $_ -match '^[0-9a-fA-F:\.]+$' })
  }
  $isDhcp = $false
  if ($dhcpMap.ContainsKey($adapter.Name)) { $isDhcp = [bool]$dhcpMap[$adapter.Name] }
  $result += [pscustomobject]@{
    name = $adapter.Name
    description = $adapter.InterfaceDescription
    dns = $servers
    dhcp = $isDhcp
    status = $adapter.Status.ToString()
  }
}
if ($result.Count -eq 0) { '[]' } else { $result | ConvertTo-Json -Depth 4 -Compress }
"#;
    let output = run_script(script, false, 90)?;
    let json = extract_json(&output)?;
    let value: Value = serde_json::from_str(&json).map_err(|error| {
        ApiError::new("parse_error", "DNS bilgileri okunamadı.").with_detail(error.to_string())
    })?;
    let mut interfaces = Vec::new();
    let items: Vec<&Value> = match &value {
        Value::Array(values) => values.iter().collect(),
        Value::Object(_) => vec![&value],
        _ => Vec::new(),
    };
    for item in items {
        let name = item
            .get("name")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_string();
        if name.is_empty() {
            continue;
        }
        let dns = item
            .get("dns")
            .and_then(|value| value.as_array())
            .map(|values| {
                values
                    .iter()
                    .filter_map(|server| server.as_str().map(str::to_string))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        interfaces.push(DnsInterface {
            name,
            description: item
                .get("description")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string(),
            dns,
            dhcp: item
                .get("dhcp")
                .and_then(|value| value.as_bool())
                .unwrap_or(false),
            status: item
                .get("status")
                .and_then(|value| value.as_str())
                .unwrap_or("Up")
                .to_string(),
        });
    }
    let mut active_servers: Vec<String> = Vec::new();
    for adapter in &interfaces {
        for server in &adapter.dns {
            if !active_servers.contains(server) {
                active_servers.push(server.clone());
            }
        }
    }
    Ok(DnsInfo {
        interfaces,
        active_servers,
    })
}

fn provider_servers(provider: &str) -> ApiResult<(&'static [&'static str], bool)> {
    match provider {
        "google" => Ok((&["8.8.8.8", "8.8.4.4"], false)),
        "cloudflare" => Ok((&["1.1.1.1", "1.0.0.1"], false)),
        "quad9" => Ok((&["9.9.9.9", "149.112.112.112"], false)),
        "adguard" => Ok((&["94.140.14.14", "94.140.15.15"], false)),
        "comodo" => Ok((&["8.26.56.26", "8.20.247.20"], false)),
        "dhcp" => Ok((&[], true)),
        _ => Err(ApiError::validation("Desteklenmeyen DNS sağlayıcısı.")),
    }
}

pub struct ApplyOutcome {
    pub result: ToolResult,
    pub rollback: Option<RollbackAction>,
    pub details: Vec<String>,
}

pub fn apply(_storage: &Storage, provider: &str, backup: bool) -> ApiResult<ApplyOutcome> {
    let (servers, reset) = provider_servers(provider)?;
    let current = info()?;
    if current.interfaces.is_empty() {
        return Err(ApiError::new(
            "no_adapter",
            "Etkin bir ağ bağlantısı bulunamadı.",
        ));
    }
    let names = current
        .interfaces
        .iter()
        .map(|adapter| adapter.name.clone())
        .collect::<Vec<_>>();
    let backup_adapters = current
        .interfaces
        .iter()
        .map(|adapter| DnsAdapterBackup {
            name: adapter.name.clone(),
            dhcp: adapter.dhcp,
            servers: adapter.dns.clone(),
        })
        .collect::<Vec<_>>();

    let names_ps = names
        .iter()
        .map(|name| quote_ps(name))
        .collect::<Vec<_>>()
        .join(",");
    let servers_ps = servers
        .iter()
        .map(|server| quote_ps(server))
        .collect::<Vec<_>>()
        .join(",");
    let script = if reset {
        format!(
            r#"
$names = @({names_ps})
foreach ($name in $names) {{
  $adapter = Get-NetAdapter -Name $name -ErrorAction SilentlyContinue
  if ($null -eq $adapter) {{ continue }}
  Set-DnsClientServerAddress -InterfaceAlias $name -ResetServerAddresses -ErrorAction Stop
}}
Clear-DnsClientCache
"#
        )
    } else {
        format!(
            r#"
$names = @({names_ps})
$servers = @({servers_ps})
foreach ($name in $names) {{
  $adapter = Get-NetAdapter -Name $name -ErrorAction SilentlyContinue
  if ($null -eq $adapter) {{ continue }}
  Set-DnsClientServerAddress -InterfaceAlias $name -ServerAddresses $servers -ErrorAction Stop
}}
Clear-DnsClientCache
"#
        )
    };
    let started = Instant::now();
    let output = run_script(&script, true, 120)?;
    let mode = if reset { "DHCP" } else { provider };
    let details = vec![
        format!("provider={mode}"),
        format!("interfaces={}", names.join(", ")),
    ];
    Ok(ApplyOutcome {
        result: ToolResult {
            success: true,
            title: "op.dns_apply".to_string(),
            output,
            duration_ms: started.elapsed().as_millis() as u64,
        },
        rollback: if backup {
            Some(RollbackAction::Dns {
                adapters: backup_adapters,
            })
        } else {
            None
        },
        details,
    })
}

pub fn restore_adapters(adapters: &[DnsAdapterBackup]) -> ApiResult<String> {
    let payload = serde_json::to_string(adapters)
        .map_err(|error| ApiError::new("backup_error", error.to_string()))?;
    let script = format!(
        r#"
$json = {json}
$items = $json | ConvertFrom-Json
if ($null -eq $items) {{ throw 'DNS yedeği boş.' }}
foreach ($item in @($items)) {{
  $adapter = Get-NetAdapter -Name $item.name -ErrorAction SilentlyContinue
  if ($null -eq $adapter) {{ continue }}
  if ($item.dhcp) {{
    Set-DnsClientServerAddress -InterfaceAlias $item.name -ResetServerAddresses -ErrorAction Stop
  }} else {{
    Set-DnsClientServerAddress -InterfaceAlias $item.name -ServerAddresses @($item.servers) -ErrorAction Stop
  }}
}}
Clear-DnsClientCache
"#,
        json = quote_ps(&payload)
    );
    run_script(&script, true, 120)
}

pub fn restore(storage: &Storage) -> ApiResult<(ToolResult, HistoryEntry)> {
    // Share the rollback lock with the generic undo path so a manual DNS
    // restore cannot interleave with `rollback_one`/`rollback_all`.
    let _guard = storage.begin_rollback()?;
    let Some((entry, action)) = storage.latest_rollback("dns") else {
        return Err(ApiError::new(
            "no_backup",
            "Geri yüklenecek bir DNS yedeği bulunamadı. Önce yedekli bir DNS değişikliği yapın.",
        ));
    };
    let RollbackAction::Dns { adapters } = action else {
        return Err(ApiError::new("invalid_backup", "DNS yedeği geçersiz."));
    };
    let started = Instant::now();
    let output = restore_adapters(&adapters)?;
    storage.mark_undone(&entry.id)?;
    let names = adapters
        .iter()
        .map(|adapter| adapter.name.clone())
        .collect::<Vec<_>>();
    let history = HistoryEntry::new(
        "op.dns_restore",
        "network",
        "DNS settings restored from backup",
        "safe",
    )
    .details(vec![
        format!("restored_from={}", entry.id),
        format!("interfaces={}", names.join(", ")),
    ]);
    storage.record(history.clone(), None)?;
    Ok((
        ToolResult {
            success: true,
            title: "op.dns_restore".to_string(),
            output,
            duration_ms: started.elapsed().as_millis() as u64,
        },
        history,
    ))
}

pub fn record_history(
    storage: &Storage,
    outcome: &ApplyOutcome,
    provider: &str,
) -> ApiResult<HistoryEntry> {
    let mut entry = HistoryEntry::new(
        "op.dns_apply",
        "network",
        format!("DNS provider set to {provider}"),
        "attention",
    )
    .details(outcome.details.clone())
    .undoable(outcome.rollback.is_some());
    entry.timestamp = now();
    storage.record(entry, outcome.rollback.clone())
}

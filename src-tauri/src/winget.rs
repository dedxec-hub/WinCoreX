use crate::error::{ApiError, ApiResult};
use crate::powershell::{quote_ps, run_script};
use crate::storage::now;
use crate::system::extract_json;
use crate::types::ToolResult;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WingetUpdate {
    pub name: String,
    pub id: String,
    pub current: String,
    pub available: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct WingetUpdates {
    pub updates: Vec<WingetUpdate>,
    pub checked_at: String,
    pub error: Option<String>,
}

fn check_script() -> &'static str {
    r#"
$command = Get-Command winget.exe -ErrorAction SilentlyContinue
if ($null -eq $command) {
  [pscustomobject]@{ installed = $false; output = ''; code = -1; rows = @() } | ConvertTo-Json -Depth 5 -Compress
  return
}
$out = (& winget.exe upgrade --include-unknown --accept-source-agreements --disable-interactivity --output-locale en-US 2>&1 | Out-String)
$code = $LASTEXITCODE
$lines = @($out -split "`r?`n")
$rows = @()
$start = -1
for ($index = 0; $index -lt $lines.Count; $index++) {
  if ($lines[$index] -match '^-{10,}\s*$') { $start = $index + 1; break }
}
if ($start -ge 0) {
  for ($index = $start; $index -lt $lines.Count; $index++) {
    $line = $lines[$index]
    if ([string]::IsNullOrWhiteSpace($line)) { continue }
    if ($line -match '^\s*\d+\s+(package|upgrade|update)') { break }
    $parts = @($line.Trim() -split '\s{2,}')
    if ($parts.Count -lt 4) { continue }
    if ($parts[1] -eq 'Id' -or $parts[0] -eq 'Name') { continue }
    $source = 'winget'
    if ($parts.Count -ge 5 -and -not [string]::IsNullOrWhiteSpace($parts[4])) { $source = $parts[4] }
    $rows += [pscustomobject]@{
      name = $parts[0]
      id = $parts[1]
      current = $parts[2]
      available = $parts[3]
      source = $source
    }
  }
}
[pscustomobject]@{ installed = $true; output = $out; code = $code; rows = @($rows) } | ConvertTo-Json -Depth 5 -Compress
"#
}

pub fn check() -> ApiResult<WingetUpdates> {
    let output = run_script(check_script(), false, 300)?;
    let json = extract_json(&output)?;
    let value: Value = serde_json::from_str(&json).map_err(|error| {
        ApiError::new("parse_error", "Winget güncelleme listesi okunamadı.")
            .with_detail(error.to_string())
    })?;
    if !value
        .get("installed")
        .and_then(|item| item.as_bool())
        .unwrap_or(false)
    {
        return Ok(WingetUpdates {
            updates: Vec::new(),
            checked_at: now(),
            error: Some(
                "Windows Paket Yöneticisi (winget) bulunamadı. Uygulama Güncelleştiricisi'ni Microsoft Store'dan yükleyin."
                    .to_string(),
            ),
        });
    }
    let updates = value
        .get("rows")
        .and_then(|item| item.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let id = item.get("id")?.as_str()?.trim();
                    if id.is_empty() {
                        return None;
                    }
                    Some(WingetUpdate {
                        name: item
                            .get("name")
                            .and_then(|value| value.as_str())
                            .unwrap_or(id)
                            .trim()
                            .to_string(),
                        id: id.to_string(),
                        current: item
                            .get("current")
                            .and_then(|value| value.as_str())
                            .unwrap_or("—")
                            .trim()
                            .to_string(),
                        available: item
                            .get("available")
                            .and_then(|value| value.as_str())
                            .unwrap_or("—")
                            .trim()
                            .to_string(),
                        source: item
                            .get("source")
                            .and_then(|value| value.as_str())
                            .unwrap_or("winget")
                            .trim()
                            .to_string(),
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let raw_output = value
        .get("output")
        .and_then(|item| item.as_str())
        .unwrap_or("");
    let error = if updates.is_empty()
        && raw_output.to_lowercase().contains("winget")
        && (raw_output.to_lowercase().contains("not recognized")
            || raw_output.to_lowercase().contains("unrecognized"))
    {
        Some(
            "Winget çalıştırılamadı. Microsoft Store üzerinden App Installer'ı kontrol edin."
                .to_string(),
        )
    } else {
        None
    };
    Ok(WingetUpdates {
        updates,
        checked_at: now(),
        error,
    })
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 200
        && id
            .chars()
            .all(|value| value.is_ascii_alphanumeric() || matches!(value, '.' | '_' | '-' | '+'))
}

pub fn upgrade(ids: &[String]) -> ApiResult<ToolResult> {
    if ids.is_empty() {
        return Err(ApiError::validation(
            "Güncellenecek en az bir uygulama seçin.",
        ));
    }
    let mut unique: Vec<&String> = Vec::new();
    for id in ids {
        if !valid_id(id) {
            return Err(ApiError::validation(
                "Geçersiz uygulama kimliği gönderildi.",
            ));
        }
        if !unique.iter().any(|item| *item == id) {
            unique.push(id);
        }
    }
    let list = unique
        .iter()
        .map(|id| quote_ps(id))
        .collect::<Vec<_>>()
        .join(",");
    let script = format!(
        r#"
$ids = @({list})
$blocks = @()
foreach ($id in $ids) {{
  $out = (& winget.exe upgrade --id $id --exact --silent --accept-package-agreements --accept-source-agreements --disable-interactivity --output-locale en-US 2>&1 | Out-String)
  $code = $LASTEXITCODE
  $blocks += "=== $id (exit $code) ===`n$out"
}}
$blocks -join "`n"
"#
    );
    let started = Instant::now();
    let output = run_script(&script, true, 3_600)?;
    Ok(ToolResult::ok(
        "op.winget_upgrade",
        output,
        started.elapsed().as_millis() as u64,
    ))
}

use crate::error::{ApiError, ApiResult};
use crate::powershell::{open_path, run_script};
use crate::storage::{RollbackAction, Storage};
use crate::system::extract_json;
use crate::types::ToolResult;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::time::Instant;

#[derive(Debug, Clone, Serialize)]
pub struct DefenderStatus {
    pub realtime: bool,
    pub cloud: bool,
    pub sample_submission: bool,
    pub antivirus_enabled: bool,
    pub tamper_protection: Option<bool>,
    pub signature_version: String,
    pub last_scan: String,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct DefenderValues {
    pub realtime: bool,
    pub cloud: u32,
    pub samples: u32,
}

const STATUS_SCRIPT: &str = r#"
$status = Get-MpComputerStatus -ErrorAction Stop
$pref = Get-MpPreference -ErrorAction Stop
$cloudRaw = 0
if ($null -ne $pref.MAPSReporting) { $cloudRaw = [int]$pref.MAPSReporting }
$submitRaw = 1
if ($null -ne $pref.SubmitSamplesConsent) { $submitRaw = [int]$pref.SubmitSamplesConsent }
$tamper = $null
try { $tamper = [bool]$status.IsTamperProtected } catch {}
$lastScan = ''
try {
  $candidates = @()
  if ($status.LastQuickScanStartTime) { $candidates += [datetime]$status.LastQuickScanStartTime }
  if ($status.LastFullScanStartTime) { $candidates += [datetime]$status.LastFullScanStartTime }
  if ($candidates.Count -gt 0) {
    $lastScan = ($candidates | Sort-Object -Descending | Select-Object -First 1).ToUniversalTime().ToString('o')
  }
} catch {}
[pscustomobject]@{
  realtime = [bool]$status.RealTimeProtectionEnabled
  cloud = ($cloudRaw -ne 0)
  sample_submission = ($submitRaw -ne 2)
  antivirus_enabled = [bool]$status.AntivirusEnabled
  tamper_protection = $tamper
  signature_version = [string]$status.AntivirusSignatureVersion
  last_scan = $lastScan
  raw_cloud = $cloudRaw
  raw_samples = $submitRaw
} | ConvertTo-Json -Compress
"#;

fn status_value() -> ApiResult<Value> {
    let output = run_script(STATUS_SCRIPT, false, 120)?;
    let json = extract_json(&output)?;
    serde_json::from_str(&json).map_err(|error| {
        ApiError::new("parse_error", "Defender durumu okunamadı.").with_detail(error.to_string())
    })
}

pub fn status() -> ApiResult<DefenderStatus> {
    let value = status_value()?;
    Ok(DefenderStatus {
        realtime: value
            .get("realtime")
            .and_then(|item| item.as_bool())
            .unwrap_or(false),
        cloud: value
            .get("cloud")
            .and_then(|item| item.as_bool())
            .unwrap_or(false),
        sample_submission: value
            .get("sample_submission")
            .and_then(|item| item.as_bool())
            .unwrap_or(false),
        antivirus_enabled: value
            .get("antivirus_enabled")
            .and_then(|item| item.as_bool())
            .unwrap_or(false),
        tamper_protection: value
            .get("tamper_protection")
            .and_then(|item| item.as_bool()),
        signature_version: value
            .get("signature_version")
            .and_then(|item| item.as_str())
            .unwrap_or("—")
            .to_string(),
        last_scan: value
            .get("last_scan")
            .and_then(|item| item.as_str())
            .unwrap_or("")
            .to_string(),
    })
}

pub fn capture() -> ApiResult<DefenderValues> {
    let value = status_value()?;
    Ok(DefenderValues {
        realtime: value
            .get("realtime")
            .and_then(|item| item.as_bool())
            .unwrap_or(false),
        cloud: value
            .get("raw_cloud")
            .and_then(|item| item.as_u64())
            .unwrap_or(0) as u32,
        samples: value
            .get("raw_samples")
            .and_then(|item| item.as_u64())
            .unwrap_or(1) as u32,
    })
}

fn validate_feature(feature: &str) -> ApiResult<()> {
    match feature {
        "realtime" | "cloud" | "samples" => Ok(()),
        _ => Err(ApiError::validation("Bilinmeyen Defender ayarı.")),
    }
}

pub fn set_feature(
    _storage: &Storage,
    feature: &str,
    enabled: bool,
    backup: bool,
    history_id: &str,
) -> ApiResult<(ToolResult, Option<RollbackAction>, Vec<String>)> {
    validate_feature(feature)?;
    let before = capture()?;
    let script = match feature {
        "realtime" => format!(
            "Set-MpPreference -DisableRealtimeMonitoring ${} -ErrorAction Stop\n",
            if enabled { "false" } else { "true" }
        ),
        "cloud" => format!(
            "Set-MpPreference -MAPSReporting {} -ErrorAction Stop\n",
            if enabled { 2 } else { 0 }
        ),
        "samples" => format!(
            "Set-MpPreference -SubmitSamplesConsent {} -ErrorAction Stop\n",
            if enabled { 1 } else { 2 }
        ),
        _ => unreachable!(),
    };
    let started = Instant::now();
    let output = run_script(&script, true, 180)?;
    let label = match feature {
        "realtime" => "real_time_protection",
        "cloud" => "cloud_protection",
        _ => "sample_submission",
    };
    let mut details = vec![
        format!("{label}={enabled}"),
        format!("history={history_id}"),
    ];
    let rollback = if backup {
        Some(RollbackAction::Defender {
            realtime: before.realtime,
            cloud: before.cloud,
            samples: before.samples,
        })
    } else {
        details.push("backup=disabled".to_string());
        None
    };
    Ok((
        ToolResult::ok(
            "op.defender",
            if output.trim().is_empty() {
                format!("{label} = {enabled}")
            } else {
                output
            },
            started.elapsed().as_millis() as u64,
        ),
        rollback,
        details,
    ))
}

pub fn scan(scan_type: &str) -> ApiResult<ToolResult> {
    let scan = match scan_type {
        "quick" => "QuickScan",
        "full" => "FullScan",
        _ => return Err(ApiError::validation("Geçersiz tarama türü.")),
    };
    let timeout = if scan_type == "full" { 21_600 } else { 7_200 };
    let started = Instant::now();
    let script = format!(
        "Start-MpScan -ScanType {scan} -ErrorAction Stop\nGet-MpComputerStatus | Select-Object -Property LastQuickScanStartTime,LastFullScanStartTime,RealTimeProtectionEnabled | Format-List | Out-String\n"
    );
    let output = run_script(&script, true, timeout)?;
    Ok(ToolResult::ok(
        "defender.scanStarted",
        if output.trim().is_empty() {
            format!("{scan} completed")
        } else {
            output
        },
        started.elapsed().as_millis() as u64,
    ))
}

pub fn reset(
    _storage: &Storage,
    backup: bool,
    history_id: &str,
) -> ApiResult<(ToolResult, Option<RollbackAction>, Vec<String>)> {
    let before = capture()?;
    let script = r#"
Set-MpPreference -DisableRealtimeMonitoring $false -ErrorAction Stop
Set-MpPreference -MAPSReporting 2 -ErrorAction Stop
Set-MpPreference -SubmitSamplesConsent 1 -ErrorAction Stop
"#;
    let started = Instant::now();
    let output = run_script(script, true, 180)?;
    Ok((
        ToolResult::ok(
            "op.defender_reset",
            if output.trim().is_empty() {
                "Defender defaults restored.".to_string()
            } else {
                output
            },
            started.elapsed().as_millis() as u64,
        ),
        if backup {
            Some(RollbackAction::Defender {
                realtime: before.realtime,
                cloud: before.cloud,
                samples: before.samples,
            })
        } else {
            None
        },
        vec![format!("history={history_id}")],
    ))
}

pub fn restore(values: &DefenderValues) -> ApiResult<String> {
    let script = format!(
        r#"
Set-MpPreference -DisableRealtimeMonitoring ${realtime} -ErrorAction Stop
Set-MpPreference -MAPSReporting {cloud} -ErrorAction Stop
Set-MpPreference -SubmitSamplesConsent {samples} -ErrorAction Stop
"#,
        realtime = if values.realtime { "false" } else { "true" },
        cloud = values.cloud,
        samples = values.samples
    );
    run_script(&script, true, 180)
}

pub fn open_security() -> ApiResult<()> {
    match open_path(Path::new("windowsdefender://"), None, false) {
        Ok(()) => Ok(()),
        Err(_) => open_path(Path::new("ms-settings:windowsdefender"), None, false),
    }
}

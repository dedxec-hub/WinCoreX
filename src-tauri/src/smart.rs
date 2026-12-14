use crate::cleanup;
use crate::error::{ApiError, ApiResult};
use crate::storage::{now, HistoryEntry, Storage};
use crate::system::{format_bytes, SystemMonitor};
use crate::tweaks;
use crate::types::ToolResult;
use serde::Serialize;
use std::time::Instant;

#[derive(Debug, Clone, Serialize)]
pub struct SmartSuggestion {
    pub id: String,
    pub category: String,
    pub title: String,
    pub description: String,
    pub risk: String,
    pub estimated_bytes: Option<u64>,
    pub recommended: bool,
    pub action: String,
    pub actionable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SmartAnalysis {
    pub suggestions: Vec<SmartSuggestion>,
    pub analyzed_at: String,
    pub total_recoverable: u64,
}

fn suggestion(
    id: &str,
    category: &str,
    risk: &str,
    estimated: Option<u64>,
    recommended: bool,
    actionable: bool,
    action: &str,
) -> SmartSuggestion {
    SmartSuggestion {
        id: id.to_string(),
        category: category.to_string(),
        title: id.to_string(),
        description: String::new(),
        risk: risk.to_string(),
        estimated_bytes: estimated,
        recommended,
        action: action.to_string(),
        actionable,
    }
}

pub fn analyze(monitor: &SystemMonitor, portable: bool) -> ApiResult<SmartAnalysis> {
    let snapshot = monitor.snapshot(portable)?;
    let sizes = cleanup::measure();
    let startup = crate::startup_features::counts();
    let visual_mode = tweaks::visual_mode().unwrap_or_else(|_| "default".to_string());

    let mut suggestions = Vec::new();
    let mut total_recoverable: u64 = 0;

    let temp_bytes = sizes
        .temp
        .saturating_add(sizes.windows_temp)
        .saturating_add(sizes.thumbnail);
    if temp_bytes >= 50 * 1024 * 1024 {
        total_recoverable = total_recoverable.saturating_add(temp_bytes);
        suggestions.push(suggestion(
            "temp_files",
            "cleanup",
            "safe",
            Some(temp_bytes),
            true,
            true,
            "cleanup:temp,windows_temp,thumbnail",
        ));
    }

    if sizes.browser >= 20 * 1024 * 1024 {
        total_recoverable = total_recoverable.saturating_add(sizes.browser);
        suggestions.push(suggestion(
            "browser_cache",
            "cleanup",
            "safe",
            Some(sizes.browser),
            true,
            true,
            "cleanup:browser",
        ));
    }

    suggestions.push(suggestion(
        "dns_cache",
        "cleanup",
        "safe",
        None,
        true,
        true,
        "cleanup:dns_cache",
    ));

    let ram_percent = if snapshot.ram_total > 0 {
        snapshot.ram_used as f64 / snapshot.ram_total as f64 * 100.0
    } else {
        0.0
    };
    if ram_percent >= 75.0 {
        let target = snapshot.ram_total * 55 / 100;
        let recoverable = snapshot.ram_used.saturating_sub(target);
        total_recoverable = total_recoverable.saturating_add(recoverable);
        suggestions.push(suggestion(
            "memory_pressure",
            "memory",
            "safe",
            if recoverable > 0 {
                Some(recoverable)
            } else {
                None
            },
            true,
            true,
            "memory",
        ));
    }

    if visual_mode != "performance" {
        suggestions.push(suggestion(
            "visual_effects",
            "system",
            "attention",
            None,
            false,
            true,
            "visual",
        ));
    }

    if startup.enabled > 8 {
        suggestions.push(suggestion(
            "startup_apps",
            "system",
            "attention",
            None,
            false,
            false,
            "review:tools",
        ));
    }

    let low_disk = snapshot
        .disks
        .iter()
        .any(|disk| disk.total > 0 && (disk.total - disk.free) as f64 / disk.total as f64 >= 0.88);
    if low_disk {
        suggestions.push(suggestion(
            "disk_low",
            "storage",
            "attention",
            None,
            false,
            false,
            "review:optimization",
        ));
    }

    Ok(SmartAnalysis {
        suggestions,
        analyzed_at: now(),
        total_recoverable,
    })
}

const ALLOWED: [&str; 5] = [
    "temp_files",
    "browser_cache",
    "dns_cache",
    "visual_effects",
    "memory_pressure",
];

fn cleanup_ids(id: &str) -> Option<&'static [&'static str]> {
    match id {
        "temp_files" => Some(&["temp", "windows_temp", "thumbnail"]),
        "browser_cache" => Some(&["browser"]),
        "dns_cache" => Some(&["dns_cache"]),
        _ => None,
    }
}

pub fn apply(
    storage: &Storage,
    monitor: &SystemMonitor,
    portable: bool,
    ids: &[String],
    backup: bool,
    language: &str,
) -> ApiResult<ToolResult> {
    if ids.is_empty() {
        return Err(ApiError::validation(
            "Uygulanacak en az bir iyileştirme seçin.",
        ));
    }
    let mut unique: Vec<String> = Vec::new();
    for id in ids {
        if !ALLOWED.contains(&id.as_str()) {
            return Err(ApiError::validation(
                "Seçilen öneri otomatik olarak uygulanamaz.",
            ));
        }
        if !unique.contains(id) {
            unique.push(id.clone());
        }
    }

    let started = Instant::now();
    let mut output = Vec::new();
    let mut total_freed: u64 = 0;
    let mut total_removed: u64 = 0;

    for id in &unique {
        if let Some(options) = cleanup_ids(id) {
            let option_strings = options
                .iter()
                .map(|value| value.to_string())
                .collect::<Vec<_>>();
            let entry = HistoryEntry::new(
                "op.cleanup",
                "cleanup",
                format!("Smart cleanup: {id}"),
                "safe",
            );
            let history_id = entry.id.clone();
            let backup_dir = if backup {
                Some(storage.backups_dir().join(format!("{history_id}-cleanup")))
            } else {
                None
            };
            let (result, rollback) = cleanup::perform(
                &option_strings,
                backup,
                backup_dir.as_deref(),
                language,
                false,
            )?;
            total_freed = total_freed.saturating_add(result.freed_bytes);
            total_removed = total_removed.saturating_add(result.removed_files);
            output.push(format!(
                "{}: {}",
                id,
                if result.summary.is_empty() {
                    format!("{} freed", format_bytes(result.freed_bytes))
                } else {
                    result.summary.clone()
                }
            ));
            let entry = entry.details(vec![
                format!("options={}", options.join(",")),
                format!("freed_bytes={}", result.freed_bytes),
                format!("removed_files={}", result.removed_files),
                format!("backup={}", result.backup),
            ]);
            storage.record(entry, rollback)?;
        } else if id == "memory_pressure" {
            let (memory, trimmed) = crate::system::clean_memory()?;
            output.push(format!(
                "memory: {} trimmed, {} free",
                trimmed,
                format_bytes(memory.free)
            ));
            let entry = HistoryEntry::new(
                "op.memory_clean",
                "system",
                format!("Working sets trimmed ({trimmed} processes)"),
                "safe",
            )
            .details(vec![
                format!("trimmed_processes={trimmed}"),
                format!("free_bytes={}", memory.free),
            ]);
            storage.record(entry, None)?;
        } else if id == "visual_effects" {
            let entry = HistoryEntry::new(
                "op.visual_effects",
                "system",
                "Visual effects set to performance",
                "attention",
            );
            let history_id = entry.id.clone();
            let (result, rollback) =
                tweaks::apply_visual(storage, "performance", backup, &history_id)?;
            output.push(result.output);
            storage.record(entry, rollback)?;
        }
    }

    let _ = monitor;
    let _ = portable;
    let summary = format!(
        "{} · {} {} · {}",
        format_bytes(total_freed),
        total_removed,
        if language == "en" { "files" } else { "dosya" },
        output.join(" | ")
    );
    Ok(ToolResult {
        success: true,
        title: "op.smart_apply".to_string(),
        output: summary,
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

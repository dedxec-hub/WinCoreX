use crate::dns;
use crate::error::{ApiError, ApiResult};
use crate::powershell::{quote_ps, run_script};
use crate::storage::{HistoryEntry, RollbackAction, Storage};
use crate::types::ToolResult;
use std::path::Path;
use std::time::Instant;

fn restore_registry(files: &[String], admin: bool) -> ApiResult<String> {
    if files.is_empty() {
        return Err(ApiError::new(
            "invalid_backup",
            "Kayıt defteri yedeği bulunamadı.",
        ));
    }
    for file in files {
        if !Path::new(file).is_file() {
            return Err(ApiError::new(
                "invalid_backup",
                format!("Yedek dosyası bulunamadı: {file}"),
            ));
        }
    }
    let mut script = String::from("$ErrorActionPreference = 'Stop'\n");
    for file in files {
        script.push_str(&format!(
            "& reg.exe import {} | Out-Null\nif ($LASTEXITCODE -ne 0) {{ throw 'Kayıt defteri yedeği geri yüklenemedi: {}' }}\n",
            quote_ps(file),
            file.replace('\'', "''")
        ));
    }
    run_script(&script, admin, 180)
}

fn restore_firewall(file: &str) -> ApiResult<String> {
    if !Path::new(file).is_file() {
        return Err(ApiError::new(
            "invalid_backup",
            "Güvenlik duvarı yedeği bulunamadı.",
        ));
    }
    let script = format!(
        "& netsh.exe advfirewall import {}\nif ($LASTEXITCODE -ne 0) {{ throw 'Güvenlik duvarı yedeği geri yüklenemedi.' }}\n",
        quote_ps(file)
    );
    run_script(&script, true, 180)
}

pub fn rollback_one(storage: &Storage, id: &str) -> ApiResult<String> {
    let action = storage
        .rollback_for(id)
        .ok_or_else(|| ApiError::new("no_backup", "Bu işlem için geri alma verisi bulunamadı."))?;
    let output = match &action {
        RollbackAction::RegistryFiles { files, admin, .. } => restore_registry(files, *admin)?,
        RollbackAction::Dns { adapters } => dns::restore_adapters(adapters)?,
        RollbackAction::FirewallConfig { file } => restore_firewall(file)?,
        RollbackAction::Defender {
            realtime,
            cloud,
            samples,
        } => crate::defender::restore(&crate::defender::DefenderValues {
            realtime: *realtime,
            cloud: *cloud,
            samples: *samples,
        })?,
    };
    storage.mark_undone(id)?;
    let entry = HistoryEntry::new(
        "op.rollback",
        "system",
        format!("Rollback completed for {id}"),
        "safe",
    )
    .details(vec![
        format!("source={id}"),
        format!("admin={}", action.requires_admin()),
    ]);
    storage.record(entry, None)?;
    Ok(if output.trim().is_empty() {
        "Geri alma tamamlandı.".to_string()
    } else {
        output
    })
}

pub fn rollback_all(storage: &Storage) -> ApiResult<String> {
    let entries = storage.history();
    let pending = entries
        .into_iter()
        .filter(|entry| entry.undoable && !entry.undone)
        .collect::<Vec<_>>();
    if pending.is_empty() {
        return Err(ApiError::new(
            "no_backup",
            "Geri alınabilecek bir işlem bulunamadı.",
        ));
    }
    let mut lines = Vec::new();
    let mut failures = 0u32;
    for entry in pending {
        match rollback_one(storage, &entry.id) {
            Ok(_) => lines.push(format!("OK: {}", entry.operation)),
            Err(error) => {
                failures += 1;
                lines.push(format!("FAILED: {} — {}", entry.operation, error.message));
            }
        }
    }
    if failures > 0 {
        return Err(ApiError::new(
            "partial_rollback",
            format!("{failures} işlem geri alınamadı. Diğerleri geri yüklendi."),
        )
        .with_detail(lines.join("\n")));
    }
    Ok(lines.join("\n"))
}

pub fn create_restore_point(label: &str) -> ApiResult<ToolResult> {
    let label = label.trim();
    if label.is_empty()
        || label.chars().count() > 200
        || label.chars().any(|value| value.is_control())
    {
        return Err(ApiError::validation("Geçersiz geri yükleme noktası adı."));
    }
    let started = Instant::now();
    let script = format!(
        r#"
$description = {label}
$drive = "$env:SystemDrive\"
try {{
  $out = (& Checkpoint-Computer -Description $description -RestorePointType 'MODIFY_SETTINGS' -ErrorAction Stop 2>&1 | Out-String)
}} catch {{
  $message = $_.Exception.Message
  if ($message -match 'frequency|24 hours|sıklık') {{
    throw 'Windows son 24 saat içinde zaten bir geri yükleme noktası oluşturdu. Sistem Koruması günlük sınırı nedeniyle yeni nokta oluşturulamadı.'
  }}
  throw "Geri yükleme noktası oluşturulamadı: $message"
}}
"Geri yükleme noktası oluşturuldu: $description`n$out"
"#,
        label = quote_ps(label)
    );
    let output = run_script(&script, true, 900)?;
    Ok(ToolResult::ok(
        "op.restore_point",
        output,
        started.elapsed().as_millis() as u64,
    ))
}

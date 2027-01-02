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

fn unsupported_legacy_xecdi(kind: &str) -> ApiResult<String> {
    Err(ApiError::new(
        "unsupported_rollback",
        format!(
            "Eski XecDPI {kind} geri alma kaydı artık desteklenmiyor; yalnızca EMYDPI kullanılabilir."
        ),
    ))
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

fn restore_power_plan_with<F>(previous_guid: &str, set_active: F) -> ApiResult<String>
where
    F: FnOnce(&str) -> ApiResult<String>,
{
    let guid = crate::power::normalize_guid(previous_guid)?;
    set_active(&guid)
}

fn execute_action(action: &RollbackAction, storage: &Storage) -> ApiResult<String> {
    match action {
        RollbackAction::RegistryFiles { files, admin, .. } => restore_registry(files, *admin),
        RollbackAction::Dns { adapters } => dns::restore_adapters(adapters),
        RollbackAction::FirewallConfig { file } => restore_firewall(file),
        RollbackAction::Defender {
            realtime,
            cloud,
            samples,
        } => crate::defender::restore(&crate::defender::DefenderValues {
            realtime: *realtime,
            cloud: *cloud,
            samples: *samples,
        }),
        RollbackAction::DpiService { .. } => unsupported_legacy_xecdi("servis"),
        RollbackAction::DpiDriver { .. } => unsupported_legacy_xecdi("sürücü"),
        RollbackAction::CleanupFiles { root, .. } => {
            crate::cleanup::restore_files(root, storage.backups_dir())
        }
        RollbackAction::RegistryValues { entries } => {
            crate::personalization::restore_registry_values(entries)
        }
        RollbackAction::PowerPlan { previous_guid, .. } => {
            restore_power_plan_with(previous_guid, |guid| {
                crate::power::activate(guid).map(|plan| {
                    format!("Güç planı geri yüklendi: {}", plan.name)
                })
            })
        }
    }
}

fn scope_detail(action: &RollbackAction) -> String {
    match action {
        RollbackAction::RegistryFiles { files, .. } => {
            format!("scope=registry:{} key(s)", files.len())
        }
        RollbackAction::Dns { adapters } => format!("scope=dns:{} adapter(s)", adapters.len()),
        RollbackAction::FirewallConfig { .. } => "scope=firewall:full configuration".to_string(),
        RollbackAction::Defender { .. } => {
            "scope=defender:realtime,cloud,samples (only these three settings)".to_string()
        }
        RollbackAction::DpiService { remove, start, .. } => format!(
            "scope=xecdi:service remove={remove} start={start} (network settings untouched)"
        ),
        RollbackAction::DpiDriver { remove, .. } => {
            format!("scope=xecdi:driver remove={remove} (DNS, firewall and Defender untouched)")
        }
        RollbackAction::CleanupFiles { count, .. } => format!(
            "scope=cleanup:backup {count} file(s) (restored from quarantine to original paths)"
        ),
        RollbackAction::RegistryValues { entries } => {
            format!("scope=personalization:{} registry value(s)", entries.len())
        }
        RollbackAction::PowerPlan {
            previous_guid,
            previous_name,
        } => format!("scope=power_plan: restore {previous_name} ({previous_guid})"),
    }
}

pub fn rollback_one(storage: &Storage, id: &str) -> ApiResult<String> {
    rollback_one_with(storage, id, |action| execute_action(action, storage))
}

fn rollback_one_with<F>(storage: &Storage, id: &str, execute: F) -> ApiResult<String>
where
    F: FnOnce(&RollbackAction) -> ApiResult<String>,
{
    let _guard = storage.begin_rollback()?;
    rollback_one_locked(storage, id, execute)
}

fn rollback_one_locked<F>(storage: &Storage, id: &str, execute: F) -> ApiResult<String>
where
    F: FnOnce(&RollbackAction) -> ApiResult<String>,
{
    let action = storage
        .rollback_for(id)
        .ok_or_else(|| ApiError::new("no_backup", "Bu işlem için geri alma verisi bulunamadı."))?;
    let source = storage
        .entry(id)
        .ok_or_else(|| ApiError::new("no_history", "Bu işlem için geçmiş kaydı bulunamadı."))?;
    // A rollback is applied at most once. The recovery data itself is kept so
    // the operation can still be audited; the history flag is the source of
    // truth for "already undone".
    if source.undone {
        return Err(ApiError::new(
            "already_undone",
            "Bu işlem zaten geri alınmış. Tekrar geri alınamaz.",
        ));
    }

    match execute(&action) {
        Ok(output) => {
            storage.mark_undone(id)?;
            let entry = HistoryEntry::new(
                "op.rollback",
                "system",
                format!("Rollback completed for {id}"),
                "safe",
            )
            .details(vec![
                format!("source={id}"),
                "status=success".to_string(),
                format!("admin={}", action.requires_admin()),
                scope_detail(&action),
            ]);
            if let Err(error) = storage.record(entry, None) {
                eprintln!(
                    "WinCore X rollback history could not be written: {}",
                    error.message
                );
            }
            Ok(if output.trim().is_empty() {
                "Geri alma tamamlandı.".to_string()
            } else {
                output
            })
        }
        Err(error) => {
            // The restore failed, so the operation is still undoable. Record a
            // failure entry (never mark it undone) and keep the recovery data
            // so the user can retry.
            let entry = HistoryEntry::new(
                "op.rollback_failed",
                "system",
                format!("Rollback failed for {id}"),
                "attention",
            )
            .details(vec![
                format!("source={id}"),
                "status=failed".to_string(),
                format!("error={}", error.message),
                scope_detail(&action),
            ]);
            if let Err(record_error) = storage.record(entry, None) {
                eprintln!(
                    "WinCore X rollback failure history could not be written: {}",
                    record_error.message
                );
            }
            Err(error)
        }
    }
}

pub fn rollback_all(storage: &Storage) -> ApiResult<String> {
    rollback_all_with(storage, |action| execute_action(action, storage))
}

fn rollback_all_with<F>(storage: &Storage, mut execute: F) -> ApiResult<String>
where
    F: FnMut(&RollbackAction) -> ApiResult<String>,
{
    let _guard = storage.begin_rollback()?;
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
        match rollback_one_locked(storage, &entry.id, &mut execute) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use uuid::Uuid;

    fn test_storage() -> (Storage, PathBuf) {
        let dir = std::env::temp_dir().join(format!("wincorex-rollback-test-{}", Uuid::new_v4()));
        let storage = Storage::test_instance(dir.clone()).expect("test storage");
        (storage, dir)
    }

    fn seed(storage: &Storage) -> String {
        let entry = HistoryEntry::new("op.test", "system", "test operation", "safe");
        let id = entry.id.clone();
        storage
            .record(
                entry,
                Some(RollbackAction::Defender {
                    realtime: true,
                    cloud: 2,
                    samples: 1,
                }),
            )
            .expect("seed history");
        id
    }

    fn cleanup(dir: &PathBuf) {
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn successful_rollback_marks_undone_and_preserves_recovery_data() {
        let (storage, dir) = test_storage();
        let id = seed(&storage);

        let result = rollback_one_with(&storage, &id, |_| Ok("restored".to_string()));
        assert!(result.is_ok(), "rollback should succeed");

        let source = storage.entry(&id).expect("source entry");
        assert!(source.undone, "successful rollback must set undone");
        assert!(
            storage.rollback_for(&id).is_some(),
            "recovery data must be preserved after a successful rollback"
        );

        let history = storage.history();
        let success = history
            .iter()
            .find(|entry| entry.operation == "op.rollback")
            .expect("success history entry");
        assert!(!success.undone);
        assert!(success.details.iter().any(|item| item == "status=success"));
        assert!(
            success
                .details
                .iter()
                .any(|item| item.starts_with("scope=defender")),
            "defender scope must be reported to the user"
        );

        cleanup(&dir);
    }

    #[test]
    fn failed_rollback_is_recorded_and_remains_retryable() {
        let (storage, dir) = test_storage();
        let id = seed(&storage);

        let first = rollback_one_with(&storage, &id, |_| {
            Err(ApiError::new("command_failed", "restore failed"))
        });
        assert!(first.is_err(), "failed restore must return an error");

        let source = storage.entry(&id).expect("source entry");
        assert!(
            !source.undone,
            "failed rollback must not mark the operation undone"
        );
        assert!(
            storage.rollback_for(&id).is_some(),
            "failed rollback must keep recovery data for retry"
        );

        let failure = storage
            .history()
            .into_iter()
            .find(|entry| entry.operation == "op.rollback_failed")
            .expect("failure history entry");
        assert_eq!(failure.risk, "attention");
        assert!(failure
            .details
            .iter()
            .any(|item| item.contains("restore failed")));

        // Retry after the failure must be allowed and succeed.
        let second = rollback_one_with(&storage, &id, |_| Ok("ok".to_string()));
        assert!(second.is_ok(), "retry should succeed");
        assert!(storage.entry(&id).expect("source entry").undone);

        cleanup(&dir);
    }

    #[test]
    fn repeated_rollback_for_same_id_is_blocked() {
        let (storage, dir) = test_storage();
        let id = seed(&storage);
        let calls = AtomicUsize::new(0);

        rollback_one_with(&storage, &id, |_| {
            calls.fetch_add(1, Ordering::SeqCst);
            Ok("ok".to_string())
        })
        .expect("first rollback");

        let error = rollback_one_with(&storage, &id, |_| {
            calls.fetch_add(1, Ordering::SeqCst);
            Ok("ok".to_string())
        })
        .expect_err("second rollback must be blocked");

        assert_eq!(error.code, "already_undone");
        assert_eq!(calls.load(Ordering::SeqCst), 1, "restore must run once");

        cleanup(&dir);
    }

    #[test]
    fn concurrent_rollback_calls_apply_the_operation_once() {
        let (storage, dir) = test_storage();
        let id = seed(&storage);
        let storage = Arc::new(storage);
        let calls = Arc::new(AtomicUsize::new(0));

        let mut handles = Vec::new();
        for _ in 0..8 {
            let storage = Arc::clone(&storage);
            let calls = Arc::clone(&calls);
            let id = id.clone();
            handles.push(std::thread::spawn(move || {
                rollback_one_with(&storage, &id, |_| {
                    calls.fetch_add(1, Ordering::SeqCst);
                    std::thread::sleep(std::time::Duration::from_millis(15));
                    Ok("ok".to_string())
                })
            }));
        }

        let results = handles
            .into_iter()
            .map(|handle| handle.join().expect("thread"))
            .collect::<Vec<_>>();
        let successes = results.iter().filter(|result| result.is_ok()).count();

        assert_eq!(successes, 1, "exactly one concurrent rollback may win");
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(storage.rollback_for(&id).is_some());

        cleanup(&dir);
    }

    #[test]
    fn rollback_all_and_rollback_one_do_not_conflict() {
        let (storage, dir) = test_storage();
        let first_id = seed(&storage);
        let second_id = seed(&storage);
        let storage = Arc::new(storage);
        let calls = Arc::new(AtomicUsize::new(0));

        let one_storage = Arc::clone(&storage);
        let one_calls = Arc::clone(&calls);
        let one_id = first_id.clone();
        let one = std::thread::spawn(move || {
            rollback_one_with(&one_storage, &one_id, |_| {
                one_calls.fetch_add(1, Ordering::SeqCst);
                std::thread::sleep(std::time::Duration::from_millis(20));
                Ok("ok".to_string())
            })
        });

        let all_storage = Arc::clone(&storage);
        let all_calls = Arc::clone(&calls);
        let all = std::thread::spawn(move || {
            rollback_all_with(&all_storage, |_| {
                all_calls.fetch_add(1, Ordering::SeqCst);
                std::thread::sleep(std::time::Duration::from_millis(20));
                Ok("ok".to_string())
            })
        });

        let one_result = one.join().expect("one thread");
        let all_result = all.join().expect("all thread");
        assert!(
            one_result.is_ok() || all_result.is_ok(),
            "at least one rollback path must complete"
        );

        assert!(storage.entry(&first_id).expect("first").undone);
        assert!(storage.entry(&second_id).expect("second").undone);
        assert_eq!(
            calls.load(Ordering::SeqCst),
            2,
            "each source operation must be restored exactly once"
        );

        cleanup(&dir);
    }

    #[test]
    fn history_and_rollback_files_stay_consistent() {
        let (storage, dir) = test_storage();
        let id = seed(&storage);
        rollback_one_with(&storage, &id, |_| Ok("ok".to_string())).expect("rollback");

        let history_text = std::fs::read_to_string(dir.join("history.json")).expect("history file");
        let rollback_text =
            std::fs::read_to_string(dir.join("rollbacks.json")).expect("rollbacks file");
        let history: Vec<HistoryEntry> = serde_json::from_str(&history_text).expect("history json");
        let rollbacks: HashMap<String, RollbackAction> =
            serde_json::from_str(&rollback_text).expect("rollbacks json");

        assert!(history.iter().any(|entry| entry.id == id && entry.undone));
        assert!(rollbacks.contains_key(&id));

        cleanup(&dir);
    }

    #[test]
    fn power_plan_restore_passes_previous_guid_to_set_active() {
        let previous = "381b4222-f694-41f0-9685-ff5bb260df2e";
        let mut called_with = None;
        let result = restore_power_plan_with(previous, |guid| {
            called_with = Some(guid.to_string());
            Ok("restored".to_string())
        });
        assert!(result.is_ok());
        assert_eq!(called_with.as_deref(), Some(previous));

        let error = restore_power_plan_with("not-a-guid", |_| {
            panic!("invalid GUID must be rejected before activation")
        })
        .expect_err("invalid rollback GUID must fail closed");
        assert_eq!(error.code, "invalid_input");
    }
}

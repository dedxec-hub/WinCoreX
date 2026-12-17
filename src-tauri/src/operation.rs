use crate::error::{ApiError, ApiResult};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// İşlem türleri — her tür bağımsız kilitlenir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OperationKind {
    MemoryTrim,
    CleanupFilesystem,
    StartupRegistry,
    Preferences,
    CleanupRollback,
}

/// İşlem durumu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OperationStatus {
    Pending,
    Running,
    Completed,
    Failed,
}

/// İşlem anlık görüsü — frontend'e gösterilir.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationSnapshot {
    pub id: String,
    pub kind: OperationKind,
    pub status: OperationStatus,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub error_message: Option<String>,
}

/// Kaynak-anahtarlı işlem koordinatörü.
///
/// Her işlem türü bağımsız bir AtomicBool kilidi kullanır. Farklı kaynakları
/// kullanan işlemler (örn. RAM temizliği ve dosya temizliği) eşzamanlı
/// çalışabilir; aynı kaynağı kullanan işlemler serileştirilir.
pub struct OperationManager {
    memory_trim: AtomicBool,
    cleanup_filesystem: AtomicBool,
    startup_registry: AtomicBool,
    preferences: AtomicBool,
    cleanup_rollback: AtomicBool,
    operations: Mutex<Vec<OperationSnapshot>>,
    next_id: Mutex<u64>,
}

impl OperationManager {
    pub fn new() -> Self {
        Self {
            memory_trim: AtomicBool::new(false),
            cleanup_filesystem: AtomicBool::new(false),
            startup_registry: AtomicBool::new(false),
            preferences: AtomicBool::new(false),
            cleanup_rollback: AtomicBool::new(false),
            operations: Mutex::new(Vec::new()),
            next_id: Mutex::new(0),
        }
    }

    fn flag_for(kind: OperationKind, manager: &OperationManager) -> &AtomicBool {
        match kind {
            OperationKind::MemoryTrim => &manager.memory_trim,
            OperationKind::CleanupFilesystem => &manager.cleanup_filesystem,
            OperationKind::StartupRegistry => &manager.startup_registry,
            OperationKind::Preferences => &manager.preferences,
            OperationKind::CleanupRollback => &manager.cleanup_rollback,
        }
    }

    /// Belirtilen tür için kilidi elde eder ve işlem kaydı oluşturur.
    pub fn begin(&self, kind: OperationKind) -> ApiResult<OperationGuard<'_>> {
        let flag = Self::flag_for(kind, self);
        if !flag
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
        {
            return Err(ApiError::busy());
        }

        let id = {
            let mut next = self.next_id.lock().unwrap();
            *next += 1;
            *next
        };

        let started_at = Some(Utc::now().to_rfc3339());
        let snapshot = OperationSnapshot {
            id: id.to_string(),
            kind,
            status: OperationStatus::Running,
            started_at,
            finished_at: None,
            error_message: None,
        };
        self.operations.lock().unwrap().push(snapshot);

        Ok(OperationGuard {
            manager: self,
            kind,
            id,
            completed: AtomicBool::new(false),
        })
    }

    fn finish(&self, id: u64, status: OperationStatus, error_message: Option<String>) {
        let mut ops = self.operations.lock().unwrap();
        if let Some(op) = ops.iter_mut().find(|o| o.id == id.to_string()) {
            op.status = status;
            op.finished_at = Some(Utc::now().to_rfc3339());
            op.error_message = error_message;
        }
    }

    /// Tüm işlem anlık görülerini döndürür (en son 50).
    pub fn get_operations(&self) -> Vec<OperationSnapshot> {
        let ops = self.operations.lock().unwrap();
        ops.iter().rev().take(50).cloned().collect()
    }
}

/// Kilidi tutan işlem koruyucusu. Drop edildiğinde kilit serbest bırakılır
/// ve işlem tamamlandı olarak kaydedilir.
pub struct OperationGuard<'a> {
    manager: &'a OperationManager,
    kind: OperationKind,
    id: u64,
    completed: AtomicBool,
}

impl<'a> Drop for OperationGuard<'a> {
    fn drop(&mut self) {
        if self.completed.load(Ordering::Relaxed) {
            return;
        }
        let flag = OperationManager::flag_for(self.kind, self.manager);
        flag.store(false, Ordering::Release);
        self.manager
            .finish(self.id, OperationStatus::Completed, None);
    }
}

impl<'a> OperationGuard<'a> {
    /// İşlemi başarılı olarak işaretler ve kilidi serbest bırakır.
    pub fn mark_completed(&self) {
        self.completed.store(true, Ordering::Release);
        let flag = OperationManager::flag_for(self.kind, self.manager);
        flag.store(false, Ordering::Release);
        self.manager
            .finish(self.id, OperationStatus::Completed, None);
    }

    /// İşlemi başarısız olarak işaretler ve kilidi serbest bırakır.
    pub fn mark_failed(&self, message: String) {
        self.completed.store(true, Ordering::Release);
        let flag = OperationManager::flag_for(self.kind, self.manager);
        flag.store(false, Ordering::Release);
        self.manager
            .finish(self.id, OperationStatus::Failed, Some(message));
    }
}

impl<'a> std::fmt::Debug for OperationGuard<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OperationGuard")
            .field("kind", &self.kind)
            .field("id", &self.id)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_operations_run_concurrently() {
        let mgr = OperationManager::new();
        let g1 = mgr.begin(OperationKind::MemoryTrim).unwrap();
        let g2 = mgr.begin(OperationKind::CleanupFilesystem).unwrap();
        // Farklı kaynaklar — ikisi de başabilir
        let ops = mgr.get_operations();
        assert_eq!(ops.len(), 2);
        assert!(ops
            .iter()
            .all(|o| matches!(o.status, OperationStatus::Running)));
        drop(g1);
        drop(g2);
    }

    #[test]
    fn same_resource_operations_conflict() {
        let mgr = OperationManager::new();
        let g1 = mgr.begin(OperationKind::MemoryTrim).unwrap();
        let result = mgr.begin(OperationKind::MemoryTrim);
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().code, "busy");
        drop(g1);
        // Kilit serbest bırakıldıktan sonra tekrar alınabilir
        let g2 = mgr.begin(OperationKind::MemoryTrim).unwrap();
        drop(g2);
    }

    #[test]
    fn different_operations_do_not_conflict() {
        let mgr = OperationManager::new();
        let _g1 = mgr.begin(OperationKind::Preferences).unwrap();
        // Preferences kilidi kullanılıyorsa da StartupRegistry alınabilir
        let _g2 = mgr.begin(OperationKind::StartupRegistry).unwrap();
    }

    #[test]
    fn guard_drop_releases_lock() {
        let mgr = OperationManager::new();
        {
            let _g = mgr.begin(OperationKind::Preferences).unwrap();
            // Kilit kullanımda
            assert!(mgr.begin(OperationKind::Preferences).is_err());
        }
        // Drop sonrası kilit serbest
        assert!(mgr.begin(OperationKind::Preferences).is_ok());
    }

    #[test]
    fn mark_completed_records_status() {
        let mgr = OperationManager::new();
        let guard = mgr.begin(OperationKind::CleanupFilesystem).unwrap();
        let id = guard.id.clone();
        guard.mark_completed();
        let ops = mgr.get_operations();
        let op = ops.iter().find(|o| o.id == id.to_string()).unwrap();
        assert_eq!(op.status, OperationStatus::Completed);
        assert!(op.finished_at.is_some());
        // Kilit serbest bırakılmış olmalı
        assert!(mgr.begin(OperationKind::CleanupFilesystem).is_ok());
    }

    #[test]
    fn mark_failed_records_error() {
        let mgr = OperationManager::new();
        let guard = mgr.begin(OperationKind::MemoryTrim).unwrap();
        let id = guard.id.clone();
        guard.mark_failed("Test hatası".to_string());
        let ops = mgr.get_operations();
        let op = ops.iter().find(|o| o.id == id.to_string()).unwrap();
        assert_eq!(op.status, OperationStatus::Failed);
        assert_eq!(op.error_message.as_deref(), Some("Test hatası"));
    }

    #[test]
    fn get_operations_limited_to_50() {
        let mgr = OperationManager::new();
        for _i in 0..60 {
            let guard = mgr.begin(OperationKind::Preferences).unwrap();
            guard.mark_completed();
            drop(guard);
        }
        let ops = mgr.get_operations();
        assert!(ops.len() <= 50);
    }
}

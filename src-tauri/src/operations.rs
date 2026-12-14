use crate::error::{ApiError, ApiResult};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize)]
pub struct ActiveOperation {
    pub id: String,
    pub label: String,
    pub resources: Vec<String>,
    pub progress: Option<u8>,
    pub cancellable: bool,
    pub cancellation_requested: bool,
}

struct RunningOperation {
    info: ActiveOperation,
    cancel: Arc<AtomicBool>,
}

#[derive(Default)]
struct State {
    active: BTreeMap<String, RunningOperation>,
    resource_owners: BTreeMap<String, String>,
}

#[derive(Default)]
pub struct OperationManager {
    next_id: AtomicU64,
    state: Mutex<State>,
}

impl OperationManager {
    pub fn begin<'a>(
        &'a self,
        resources: &[&str],
        label: &str,
        cancellable: bool,
    ) -> ApiResult<OperationGuard<'a>> {
        self.begin_owned(
            resources.iter().map(|key| (*key).to_string()),
            label,
            cancellable,
        )
    }

    pub fn begin_owned<'a>(
        &'a self,
        resources: impl IntoIterator<Item = String>,
        label: &str,
        cancellable: bool,
    ) -> ApiResult<OperationGuard<'a>> {
        let resources: BTreeSet<String> = resources.into_iter().collect();
        if resources.is_empty() {
            return Err(ApiError::validation(
                "İşlem için kaynak anahtarı belirtilmedi.",
            ));
        }
        let mut state = self
            .state
            .lock()
            .map_err(|_| ApiError::new("operation_manager", "İşlem yöneticisi kullanılamıyor."))?;
        if let Some((resource, owner)) = resources.iter().find_map(|resource| {
            state
                .resource_owners
                .get(resource)
                .map(|owner| (resource, owner))
        }) {
            let owner_label = state
                .active
                .get(owner)
                .map(|operation| operation.info.label.as_str())
                .unwrap_or("başka bir işlem");
            return Err(ApiError::busy().with_detail(format!(
                "{resource} kaynağı {owner_label} tarafından kullanılıyor."
            )));
        }

        let id = format!("op-{}", self.next_id.fetch_add(1, Ordering::Relaxed) + 1);
        let cancel = Arc::new(AtomicBool::new(false));
        let info = ActiveOperation {
            id: id.clone(),
            label: label.to_string(),
            resources: resources.iter().cloned().collect(),
            progress: None,
            cancellable,
            cancellation_requested: false,
        };
        for resource in &resources {
            state.resource_owners.insert(resource.clone(), id.clone());
        }
        state.active.insert(
            id.clone(),
            RunningOperation {
                info,
                cancel: cancel.clone(),
            },
        );
        Ok(OperationGuard {
            manager: self,
            id,
            resources: resources.into_iter().collect(),
            cancel,
        })
    }

    pub fn active(&self) -> Vec<ActiveOperation> {
        self.state
            .lock()
            .map(|state| {
                state
                    .active
                    .values()
                    .map(|op| {
                        let mut info = op.info.clone();
                        info.cancellation_requested = op.cancel.load(Ordering::Acquire);
                        info
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn cancel(&self, id: &str) -> ApiResult<()> {
        let state = self
            .state
            .lock()
            .map_err(|_| ApiError::new("operation_manager", "İşlem yöneticisi kullanılamıyor."))?;
        let operation = state
            .active
            .get(id)
            .ok_or_else(|| ApiError::new("operation_not_found", "İşlem artık etkin değil."))?;
        if !operation.info.cancellable {
            return Err(ApiError::new(
                "operation_not_cancellable",
                "Bu işlem güvenli biçimde iptal edilemiyor.",
            ));
        }
        operation.cancel.store(true, Ordering::Release);
        Ok(())
    }
}

pub struct OperationGuard<'a> {
    manager: &'a OperationManager,
    id: String,
    resources: Vec<String>,
    cancel: Arc<AtomicBool>,
}

impl OperationGuard<'_> {
    pub fn cancel_flag(&self) -> &AtomicBool {
        &self.cancel
    }

    pub fn report_progress(&self, progress: u8) {
        if let Ok(mut state) = self.manager.state.lock() {
            if let Some(operation) = state.active.get_mut(&self.id) {
                operation.info.progress = Some(progress.min(100));
            }
        }
    }
}

impl Drop for OperationGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut state) = self.manager.state.lock() {
            state.active.remove(&self.id);
            for resource in &self.resources {
                if state.resource_owners.get(resource) == Some(&self.id) {
                    state.resource_owners.remove(resource);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_resources_run_concurrently() {
        let manager = OperationManager::default();
        let cleanup = manager.begin(&["disk:cleanup"], "cleanup", false).unwrap();
        let memory = manager
            .begin(&["memory:working_sets"], "memory", true)
            .unwrap();
        let defender = manager
            .begin(&["defender:scan"], "Defender scan", false)
            .unwrap();
        assert_eq!(manager.active().len(), 3);
        drop((cleanup, memory, defender));
        assert!(manager.active().is_empty());
    }

    #[test]
    fn conflicting_resource_is_rejected_and_released() {
        let manager = OperationManager::default();
        let first = manager.begin(&["network:adapter"], "dns", false).unwrap();
        let error = manager
            .begin(&["network:adapter"], "reset", false)
            .err()
            .unwrap();
        assert_eq!(error.code, "busy");
        drop(first);
        assert!(manager.begin(&["network:adapter"], "reset", false).is_ok());
    }

    #[test]
    fn cancellation_is_scoped_to_one_operation() {
        let manager = OperationManager::default();
        let first = manager.begin(&["memory:a"], "first", true).unwrap();
        let second = manager.begin(&["memory:b"], "second", true).unwrap();
        let first_id = first.id.clone();
        manager.cancel(&first_id).unwrap();
        assert!(first.cancel_flag().load(Ordering::Acquire));
        assert!(!second.cancel_flag().load(Ordering::Acquire));
    }

    #[test]
    fn progress_is_reported_per_operation() {
        let manager = OperationManager::default();
        let first = manager.begin(&["memory:a"], "first", true).unwrap();
        let second = manager.begin(&["disk:b"], "second", false).unwrap();
        first.report_progress(42);
        let active = manager.active();
        assert_eq!(
            active.iter().find(|op| op.id == first.id).unwrap().progress,
            Some(42)
        );
        assert_eq!(
            active
                .iter()
                .find(|op| op.id == second.id)
                .unwrap()
                .progress,
            None
        );
    }

    #[test]
    fn non_cancellable_operation_rejects_cancel_request() {
        let manager = OperationManager::default();
        let operation = manager.begin(&["defender:scan"], "scan", false).unwrap();
        let error = manager.cancel(&operation.id).unwrap_err();
        assert_eq!(error.code, "operation_not_cancellable");
        assert!(!operation.cancel_flag().load(Ordering::Acquire));
    }

    #[test]
    fn errors_do_not_hold_resource_locks() {
        let manager = OperationManager::default();
        {
            let _operation = manager.begin(&["disk:cleanup"], "cleanup", false).unwrap();
            let result: ApiResult<()> = Err(ApiError::new("failed", "failure"));
            assert_eq!(result.unwrap_err().code, "failed");
        }
        assert!(manager.begin(&["disk:cleanup"], "retry", false).is_ok());
    }
}

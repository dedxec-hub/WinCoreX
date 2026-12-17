use serde::Serialize;

/// One row of the Processes page. `memory_percent` is the process working set
/// relative to physical RAM, matching what Task Manager calls "Memory %".
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub memory_mb: f64,
    pub memory_percent: f64,
}

/// Metadata describing how the updater is configured for this build.
#[derive(Debug, Clone, Serialize)]
pub struct UpdaterConfig {
    pub configured: bool,
    pub secure: bool,
    pub current_version: String,
    pub endpoints: Vec<String>,
}

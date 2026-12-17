use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct DpiConfig {
    pub profiles_dir: PathBuf,
    pub engine_path: PathBuf,
    pub parameters: Vec<String>,
}

impl DpiConfig {
    pub fn new() -> Self {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let root = base.join("WinCore X Lite").join("dpi");
        Self {
            profiles_dir: root.join("profiles"),
            engine_path: root.join("zapret2").join("zapret2.exe"),
            parameters: Vec::new(),
        }
    }
}

impl Default for DpiConfig {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug)]
pub struct Zapret2Motor {
    config: DpiConfig,
    running: bool,
}

impl Zapret2Motor {
    pub fn new(config: DpiConfig) -> Self {
        Self {
            config,
            running: false,
        }
    }

    pub fn config(&self) -> &DpiConfig {
        &self.config
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn set_running(&mut self, running: bool) {
        self.running = running;
    }
}

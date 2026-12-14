use crate::error::{ApiError, ApiResult};
use crate::powershell::{run_script, wide};
use serde::Serialize;
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
};

#[derive(Debug, Clone, Serialize)]
pub struct DiskInfo {
    pub name: String,
    pub mount: String,
    pub file_system: String,
    pub total: u64,
    pub free: u64,
    pub removable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemHealth {
    pub score: u32,
    pub status: String,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemSnapshot {
    pub cpu_percent: f32,
    pub ram_used: u64,
    pub ram_total: u64,
    pub ram_free: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    pub uptime_secs: u64,
    pub disks: Vec<DiskInfo>,
    pub health: SystemHealth,
    pub is_admin: bool,
    pub os_name: String,
    pub os_version: String,
    pub hostname: String,
    pub app_version: String,
    pub is_portable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MemoryInfo {
    pub used: u64,
    pub total: u64,
    pub free: u64,
    pub commit_used: u64,
    pub commit_total: u64,
    pub cached: u64,
}

#[derive(Debug, Clone, Default)]
struct CpuCounter {
    last_idle: u64,
    last_kernel: u64,
    last_user: u64,
    initialized: bool,
}

impl CpuCounter {
    fn usage(&mut self) -> f32 {
        let (idle, kernel, user) = read_system_times();
        if !self.initialized {
            self.last_idle = idle;
            self.last_kernel = kernel;
            self.last_user = user;
            self.initialized = true;
            return 0.0;
        }
        let idle_delta = idle.saturating_sub(self.last_idle);
        let kernel_delta = kernel.saturating_sub(self.last_kernel);
        let user_delta = user.saturating_sub(self.last_user);
        self.last_idle = idle;
        self.last_kernel = kernel;
        self.last_user = user;
        let total = kernel_delta.saturating_add(user_delta);
        if total == 0 {
            return 0.0;
        }
        let busy = total.saturating_sub(idle_delta);
        ((busy as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
    }
}

pub struct SystemMonitor {
    cpu: Mutex<CpuCounter>,
    cached_disks: Mutex<Option<(std::time::Instant, Vec<DiskInfo>)>>,
}

impl Default for SystemMonitor {
    fn default() -> Self {
        Self {
            cpu: Mutex::new(CpuCounter::default()),
            cached_disks: Mutex::new(None),
        }
    }
}

/// The application version, read from `package.json` at compile time. This is
/// the single source of truth shared with the frontend (Vite injects
/// `__APP_VERSION__` from the same file) and the Tauri config (which references
/// it by path). The Cargo.toml version is only a fallback.
fn app_version() -> &'static str {
    static VERSION: OnceLock<String> = OnceLock::new();
    VERSION
        .get_or_init(|| {
            serde_json::from_str::<serde_json::Value>(include_str!("../../package.json"))
                .ok()
                .and_then(|value| {
                    value
                        .get("version")
                        .and_then(|version| version.as_str())
                        .map(str::to_string)
                })
                .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string())
        })
        .as_str()
}

impl SystemMonitor {
    /// Take one CPU sample so the first snapshot requested by the UI already
    /// has a meaningful delta instead of showing 0 %.
    pub fn prime(&self) {
        if let Ok(mut counter) = self.cpu.lock() {
            counter.usage();
        }
    }

    pub fn snapshot(&self, is_portable: bool) -> ApiResult<SystemSnapshot> {
        let cpu_percent = self
            .cpu
            .lock()
            .map_err(|_| ApiError::new("state_error", "CPU sayacı okunamadı."))?
            .usage();
        let memory = memory_info()?;
        let disks = self.disks()?;
        let (os_name, os_version) = os_details();
        let uptime_secs = uptime()?;
        let health = health(&cpu_percent, &memory, &disks);
        Ok(SystemSnapshot {
            cpu_percent,
            ram_used: memory.used,
            ram_total: memory.total,
            ram_free: memory.free,
            swap_used: memory.commit_used,
            swap_total: memory.commit_total,
            uptime_secs,
            disks,
            health,
            is_admin: crate::powershell::is_admin(),
            os_name,
            os_version,
            hostname: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows".to_string()),
            app_version: app_version().to_string(),
            is_portable,
        })
    }

    fn disks(&self) -> ApiResult<Vec<DiskInfo>> {
        let mut guard = self
            .cached_disks
            .lock()
            .map_err(|_| ApiError::new("state_error", "Disk bilgisi okunamadı."))?;
        if let Some((at, disks)) = guard.as_ref() {
            if at.elapsed() < std::time::Duration::from_secs(12) {
                return Ok(disks.clone());
            }
        }
        let disks = read_disks();
        *guard = Some((std::time::Instant::now(), disks.clone()));
        Ok(disks)
    }
}

#[repr(C)]
#[allow(non_snake_case)]
struct MemoryStatusEx {
    dwLength: u32,
    dwMemoryLoad: u32,
    ullTotalPhys: u64,
    ullAvailPhys: u64,
    ullTotalPageFile: u64,
    ullAvailPageFile: u64,
    ullTotalVirtual: u64,
    ullAvailVirtual: u64,
    ullAvailExtendedVirtual: u64,
}

#[repr(C)]
#[allow(non_snake_case)]
struct PerformanceInformation {
    cb: usize,
    CommitTotal: usize,
    CommitLimit: usize,
    CommitPeak: usize,
    PhysicalTotal: usize,
    PhysicalAvailable: usize,
    SystemCache: usize,
    KernelTotal: usize,
    KernelPaged: usize,
    KernelNonpaged: usize,
    PageSize: usize,
    HandleCount: u32,
    ProcessCount: u32,
    ThreadCount: u32,
}

#[repr(C)]
struct FileTime {
    low: u32,
    high: u32,
}

impl FileTime {
    fn value(&self) -> u64 {
        ((self.high as u64) << 32) | self.low as u64
    }
}

#[link(name = "kernel32")]
extern "system" {
    fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
    fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    fn GetTickCount64() -> u64;
}

#[link(name = "psapi")]
extern "system" {
    fn GetPerformanceInfo(info: *mut PerformanceInformation, size: u32) -> i32;
}

fn read_system_times() -> (u64, u64, u64) {
    let mut idle = FileTime { low: 0, high: 0 };
    let mut kernel = FileTime { low: 0, high: 0 };
    let mut user = FileTime { low: 0, high: 0 };
    let success = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    if success == 0 {
        (0, 0, 0)
    } else {
        (idle.value(), kernel.value(), user.value())
    }
}

fn uptime() -> ApiResult<u64> {
    let milliseconds = unsafe { GetTickCount64() };
    Ok(milliseconds / 1000)
}

pub fn memory_info() -> ApiResult<MemoryInfo> {
    let mut status = MemoryStatusEx {
        dwLength: std::mem::size_of::<MemoryStatusEx>() as u32,
        dwMemoryLoad: 0,
        ullTotalPhys: 0,
        ullAvailPhys: 0,
        ullTotalPageFile: 0,
        ullAvailPageFile: 0,
        ullTotalVirtual: 0,
        ullAvailVirtual: 0,
        ullAvailExtendedVirtual: 0,
    };
    let success = unsafe { GlobalMemoryStatusEx(&mut status) };
    if success == 0 {
        return Err(ApiError::new("memory_error", "Bellek bilgisi okunamadı."));
    }

    let total = status.ullTotalPhys;
    let free = status.ullAvailPhys;
    let used = total.saturating_sub(free);

    let mut performance = PerformanceInformation {
        cb: std::mem::size_of::<PerformanceInformation>(),
        CommitTotal: 0,
        CommitLimit: 0,
        CommitPeak: 0,
        PhysicalTotal: 0,
        PhysicalAvailable: 0,
        SystemCache: 0,
        KernelTotal: 0,
        KernelPaged: 0,
        KernelNonpaged: 0,
        PageSize: 4096,
        HandleCount: 0,
        ProcessCount: 0,
        ThreadCount: 0,
    };
    let perf_ok = unsafe {
        GetPerformanceInfo(
            &mut performance,
            std::mem::size_of::<PerformanceInformation>() as u32,
        ) != 0
    };
    let page_size = if performance.PageSize > 0 {
        performance.PageSize as u64
    } else {
        4096
    };
    let commit_used = if perf_ok {
        performance.CommitTotal as u64 * page_size
    } else {
        total.saturating_sub(free)
    };
    let commit_total = if perf_ok {
        performance.CommitLimit as u64 * page_size
    } else {
        status.ullTotalPageFile
    };
    let cached = if perf_ok {
        performance.SystemCache as u64 * page_size
    } else {
        0
    };

    Ok(MemoryInfo {
        used,
        total,
        free,
        commit_used,
        commit_total,
        cached,
    })
}

fn read_disks() -> Vec<DiskInfo> {
    let mask = unsafe { GetLogicalDrives() };
    let mut disks = Vec::new();
    for index in 2u32..26 {
        if mask & (1 << index) == 0 {
            continue;
        }
        let letter = (b'A' + index as u8) as char;
        let mount = format!("{letter}:\\");
        let mount_wide = wide(&mount);
        let drive_type = unsafe { GetDriveTypeW(mount_wide.as_ptr()) };
        // DRIVE_REMOVABLE = 2, DRIVE_FIXED = 3. Remote/CD drives are excluded from storage health.
        if drive_type != 2 && drive_type != 3 {
            continue;
        }
        let mut free_to_caller = 0u64;
        let mut total = 0u64;
        let mut total_free = 0u64;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                mount_wide.as_ptr(),
                &mut free_to_caller,
                &mut total,
                &mut total_free,
            )
        };
        if ok == 0 || total == 0 {
            continue;
        }
        let mut label_buffer = vec![0u16; 261];
        let mut fs_buffer = vec![0u16; 261];
        let mut serial = 0u32;
        let mut max_component = 0u32;
        let mut flags = 0u32;
        let volume_ok = unsafe {
            GetVolumeInformationW(
                mount_wide.as_ptr(),
                label_buffer.as_mut_ptr(),
                label_buffer.len() as u32,
                &mut serial,
                &mut max_component,
                &mut flags,
                fs_buffer.as_mut_ptr(),
                fs_buffer.len() as u32,
            )
        };
        let label = if volume_ok != 0 {
            String::from_utf16_lossy(
                &label_buffer[..label_buffer
                    .iter()
                    .position(|value| *value == 0)
                    .unwrap_or(0)],
            )
        } else {
            String::new()
        };
        let file_system = if volume_ok != 0 {
            String::from_utf16_lossy(
                &fs_buffer[..fs_buffer.iter().position(|value| *value == 0).unwrap_or(0)],
            )
        } else {
            "—".to_string()
        };
        disks.push(DiskInfo {
            name: if label.is_empty() {
                file_system.clone()
            } else {
                label
            },
            mount,
            file_system,
            total,
            free: total_free,
            removable: drive_type == 2,
        });
    }
    disks
}

pub fn windows_build() -> u32 {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion")
        .and_then(|key| key.get_value::<String, _>("CurrentBuildNumber"))
        .ok()
        .and_then(|value| value.trim().parse::<u32>().ok())
        .unwrap_or(0)
}

pub fn windows_edition() -> String {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion")
        .and_then(|key| key.get_value::<String, _>("EditionID"))
        .unwrap_or_default()
}

fn os_details() -> (String, String) {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    let mut product = "Windows".to_string();
    let mut display_version = String::new();
    let mut build = "0".to_string();
    let mut ubr = 0u32;
    if let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion")
    {
        product = key.get_value("ProductName").unwrap_or(product);
        display_version = key.get_value("DisplayVersion").unwrap_or_default();
        build = key
            .get_value::<String, _>("CurrentBuildNumber")
            .unwrap_or(build);
        ubr = key.get_value("UBR").unwrap_or(0);
    }
    if build.parse::<u32>().unwrap_or(0) >= 22000 {
        product = product.replace("Windows 10", "Windows 11");
    }
    let name = if display_version.is_empty() {
        product
    } else {
        format!("{product} {display_version}")
    };
    (name, format!("10.0.{build}.{ubr}"))
}

fn health(cpu: &f32, memory: &MemoryInfo, disks: &[DiskInfo]) -> SystemHealth {
    let mut score: f64 = 100.0;
    let mut issues = Vec::new();
    let ram_percent = if memory.total > 0 {
        memory.used as f64 / memory.total as f64 * 100.0
    } else {
        0.0
    };
    if ram_percent > 80.0 {
        score -= ((ram_percent - 80.0) * 1.1).min(18.0);
        issues.push("ram_high".to_string());
    }
    let mut worst_disk = 0.0f64;
    for disk in disks {
        if disk.total > 0 {
            let used = (disk.total - disk.free) as f64 / disk.total as f64 * 100.0;
            worst_disk = worst_disk.max(used);
        }
    }
    if worst_disk > 85.0 {
        score -= ((worst_disk - 85.0) * 1.3).min(15.0);
        issues.push("disk_low".to_string());
    }
    if *cpu > 85.0 {
        score -= ((*cpu - 85.0) as f64 * 0.5).min(8.0);
        issues.push("cpu_high".to_string());
    }
    let score = score.clamp(0.0, 100.0).round() as u32;
    let status = if score >= 85 {
        "healthy"
    } else if score >= 60 {
        "attention"
    } else {
        "critical"
    };
    SystemHealth {
        score,
        status: status.to_string(),
        issues,
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemInfoDisk {
    pub model: String,
    pub size: String,
    pub r#type: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemInfo {
    pub cpu: String,
    pub cores: String,
    pub gpu: String,
    pub vram: String,
    pub ram: String,
    pub ram_speed: String,
    pub motherboard: String,
    pub bios: String,
    pub disks: Vec<SystemInfoDisk>,
    pub os: String,
    pub hostname: String,
}

pub fn system_info() -> ApiResult<SystemInfo> {
    let script = r#"
$cpu = Get-CimInstance Win32_Processor | Select-Object -First 1 Name,NumberOfCores,NumberOfLogicalProcessors
$gpu = Get-CimInstance Win32_VideoController | Sort-Object AdapterRAM -Descending | Select-Object -First 1 Name,AdapterRAM
$ramModules = @(Get-CimInstance Win32_PhysicalMemory)
$ramTotal = ($ramModules | Measure-Object -Property Capacity -Sum).Sum
$ramSpeed = ($ramModules | Select-Object -First 1 -ExpandProperty Speed)
$board = Get-CimInstance Win32_BaseBoard | Select-Object -First 1 Manufacturer,Product
$bios = Get-CimInstance Win32_BIOS | Select-Object -First 1 Manufacturer,SMBIOSBIOSVersion,ReleaseDate
$os = Get-CimInstance Win32_OperatingSystem | Select-Object -First 1 Caption,Version
$disks = @(Get-PhysicalDisk | Select-Object FriendlyName,Size,MediaType)
$payload = [ordered]@{
  cpu = @{ name = $cpu.Name; cores = $cpu.NumberOfCores; threads = $cpu.NumberOfLogicalProcessors }
  gpu = @{ name = $gpu.Name; vram = $gpu.AdapterRAM }
  ram = @{ total = $ramTotal; speed = $ramSpeed }
  motherboard = @{ manufacturer = $board.Manufacturer; product = $board.Product }
  bios = @{ manufacturer = $bios.Manufacturer; version = $bios.SMBIOSBIOSVersion; date = $bios.ReleaseDate }
  disks = $disks
  os = @{ caption = $os.Caption; version = $os.Version }
  hostname = $env:COMPUTERNAME
}
$payload | ConvertTo-Json -Depth 6 -Compress
"#;
    let output = run_script(script, false, 120)?;
    let json = extract_json(&output)?;
    let value: serde_json::Value = serde_json::from_str(&json).map_err(|error| {
        ApiError::new("parse_error", "Sistem bilgileri okunamadı.").with_detail(error.to_string())
    })?;
    let get_str = |path: &[&str]| -> String {
        let mut current = &value;
        for key in path {
            current = current.get(*key).unwrap_or(&serde_json::Value::Null);
        }
        match current {
            serde_json::Value::String(text) => text.clone(),
            serde_json::Value::Number(number) => number.to_string(),
            _ => String::new(),
        }
    };
    let cpu_name = get_str(&["cpu", "name"]);
    let cores = get_str(&["cpu", "cores"]);
    let threads = get_str(&["cpu", "threads"]);
    let gpu_name = get_str(&["gpu", "name"]);
    let vram_raw = value
        .pointer("/gpu/vram")
        .and_then(|item| item.as_u64())
        .unwrap_or(0);
    let ram_total = value
        .pointer("/ram/total")
        .and_then(|item| item.as_u64())
        .unwrap_or(0);
    let ram_speed = get_str(&["ram", "speed"]);
    let board_manufacturer = get_str(&["motherboard", "manufacturer"]);
    let board_product = get_str(&["motherboard", "product"]);
    let bios_manufacturer = get_str(&["bios", "manufacturer"]);
    let bios_version = get_str(&["bios", "version"]);
    let os_name = get_str(&["os", "caption"]);
    let os_version = get_str(&["os", "version"]);
    let disks = value
        .get("disks")
        .and_then(|item| item.as_array())
        .map(|items| {
            items
                .iter()
                .map(|disk| SystemInfoDisk {
                    model: disk
                        .get("FriendlyName")
                        .and_then(|item| item.as_str())
                        .unwrap_or("Disk")
                        .to_string(),
                    size: disk
                        .get("Size")
                        .and_then(|item| item.as_u64())
                        .map(format_bytes)
                        .unwrap_or_else(|| "—".to_string()),
                    r#type: disk
                        .get("MediaType")
                        .map(|item| match item {
                            serde_json::Value::Number(number) => match number.as_u64() {
                                Some(3) => "HDD".to_string(),
                                Some(4) => "SSD".to_string(),
                                Some(5) => "SCM".to_string(),
                                _ => "—".to_string(),
                            },
                            serde_json::Value::String(text) => text.clone(),
                            _ => "—".to_string(),
                        })
                        .unwrap_or_else(|| "—".to_string()),
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(SystemInfo {
        cpu: if cpu_name.is_empty() {
            "—".to_string()
        } else {
            cpu_name
        },
        cores: if cores.is_empty() {
            "—".to_string()
        } else {
            format!("{cores}C / {threads}T")
        },
        gpu: if gpu_name.is_empty() {
            "—".to_string()
        } else {
            gpu_name
        },
        vram: if vram_raw > 0 {
            format_bytes(vram_raw)
        } else {
            "—".to_string()
        },
        ram: format_bytes(ram_total),
        ram_speed: if ram_speed.is_empty() {
            "—".to_string()
        } else {
            format!("{ram_speed} MHz")
        },
        motherboard: format!("{board_manufacturer} {board_product}")
            .trim()
            .to_string(),
        bios: format!("{bios_manufacturer} {bios_version}")
            .trim()
            .to_string(),
        disks,
        os: if os_name.is_empty() {
            os_details().0
        } else {
            format!("{os_name} · {os_version}")
        },
        hostname: get_str(&["hostname"]),
    })
}

pub fn clean_memory() -> ApiResult<(MemoryInfo, u32)> {
    clean_memory_with(&std::sync::atomic::AtomicBool::new(false), |_| {})
}

pub fn clean_memory_with(
    cancel: &std::sync::atomic::AtomicBool,
    mut progress: impl FnMut(u8),
) -> ApiResult<(MemoryInfo, u32)> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::{EmptyWorkingSet, EnumProcesses};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
    };

    let mut process_ids = vec![0u32; 8192];
    let mut needed = 0u32;
    let capacity_bytes = (process_ids.len() * std::mem::size_of::<u32>()) as u32;
    let ok = unsafe { EnumProcesses(process_ids.as_mut_ptr(), capacity_bytes, &mut needed) };
    if ok == 0 {
        return Err(ApiError::new(
            "memory_error",
            "Çalışan işlemler listelenemedi.",
        ));
    }
    let count = (needed as usize / std::mem::size_of::<u32>()).min(process_ids.len());
    let current = std::process::id();
    let trimmed = trim_process_ids(
        cancel,
        &process_ids[..count],
        current,
        &mut progress,
        |process_id| {
            let handle = unsafe {
                OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA,
                    0,
                    process_id,
                )
            };
            if handle.is_null() {
                return false;
            }
            let success = unsafe { EmptyWorkingSet(handle) };
            unsafe {
                CloseHandle(handle);
            }
            success != 0
        },
    )?;
    Ok((memory_info()?, trimmed))
}

fn trim_process_ids(
    cancel: &std::sync::atomic::AtomicBool,
    process_ids: &[u32],
    current_process: u32,
    progress: &mut impl FnMut(u8),
    mut trim: impl FnMut(u32) -> bool,
) -> ApiResult<u32> {
    let mut trimmed = 0u32;
    let count = process_ids.len();
    for (index, process_id) in process_ids.iter().enumerate() {
        if cancel.load(std::sync::atomic::Ordering::Acquire) {
            return Err(
                ApiError::new("cancelled", "RAM temizliği iptal edildi.").with_detail(format!(
                    "İptal öncesi temizlenen process working set sayısı: {trimmed}."
                )),
            );
        }
        if index % 64 == 0 || index + 1 == count {
            let value = if count == 0 {
                100
            } else {
                (((index + 1) * 100) / count) as u8
            };
            progress(value);
        }
        if *process_id != 0 && *process_id != current_process && trim(*process_id) {
            trimmed += 1;
        }
    }
    if cancel.load(std::sync::atomic::Ordering::Acquire) {
        return Err(
            ApiError::new("cancelled", "RAM temizliği iptal edildi.").with_detail(format!(
                "İptal öncesi temizlenen process working set sayısı: {trimmed}."
            )),
        );
    }
    Ok(trimmed)
}

pub fn extract_json(output: &str) -> ApiResult<String> {
    let object_start = output.find('{');
    let array_start = output.find("[{");
    let (start, closing) = match (object_start, array_start) {
        (Some(object), Some(array)) if array < object => (array, ']'),
        (Some(object), _) => (object, '}'),
        (None, Some(array)) => (array, ']'),
        (None, None) => {
            return Err(ApiError::new("parse_error", "Sistem yanıtı okunamadı.")
                .with_detail(output.to_string()))
        }
    };
    let end = output.rfind(closing).ok_or_else(|| {
        ApiError::new("parse_error", "Sistem yanıtı okunamadı.").with_detail(output.to_string())
    })?;
    if end < start {
        return Err(ApiError::new("parse_error", "Sistem yanıtı okunamadı.")
            .with_detail(output.to_string()));
    }
    Ok(output[start..=end].to_string())
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    if bytes == 0 {
        return "0 B".to_string();
    }

    // Integer-only unit selection and rounding. Floating point logarithms can
    // drift by one unit at the 1024 boundary and lose precision for large u64
    // values, so the divisor is tracked directly in u128.
    let bytes = bytes as u128;
    let mut exponent = 0usize;
    let mut divisor: u128 = 1;
    while exponent + 1 < UNITS.len() && bytes >= divisor * 1024 {
        divisor *= 1024;
        exponent += 1;
    }

    if exponent == 0 {
        return format!("{bytes} B");
    }

    let mut whole = bytes / divisor;
    let remainder = bytes % divisor;
    let mut tenths = (remainder * 10 + divisor / 2) / divisor;
    if tenths == 10 {
        whole += 1;
        tenths = 0;
    }
    format!("{whole}.{tenths} {}", UNITS[exponent])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_cleanup_cancellation_stops_at_process_boundaries() {
        use std::sync::atomic::{AtomicBool, Ordering};

        let cancel = AtomicBool::new(false);
        let calls = std::cell::Cell::new(0u32);
        let result = trim_process_ids(&cancel, &[10, 11, 12, 13], 99, &mut |_| {}, |pid| {
            assert!(pid == 10 || pid == 11);
            let count = calls.get() + 1;
            calls.set(count);
            if count == 2 {
                cancel.store(true, Ordering::Release);
            }
            true
        });
        let error = result.unwrap_err();
        assert_eq!(error.code, "cancelled");
        assert!(error.detail.unwrap().contains("2"));
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn format_bytes_uses_integer_boundaries() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1023), "1023 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(1024 * 1024), "1.0 MB");
        assert_eq!(format_bytes(1024 * 1024 + 1), "1.0 MB");
        assert_eq!(format_bytes(1024 * 1024 * 1024), "1.0 GB");
        assert_eq!(format_bytes(1024 * 1024 * 1024 * 1024), "1.0 TB");
        assert_eq!(format_bytes(1024 * 1024 * 1024 * 1024 * 1024), "1.0 PB");
        assert_eq!(format_bytes(u64::MAX), "16384.0 PB");
    }

    #[test]
    fn format_bytes_preserves_the_legacy_rounding_boundary() {
        // 1 MiB - 1 byte still rounds to 1024.0 KB, matching the previous
        // implementation's output at this boundary.
        assert_eq!(format_bytes(1024 * 1024 - 1), "1024.0 KB");
    }

    #[test]
    fn app_version_reads_package_json() {
        // The version exposed to the UI must come from package.json, the single
        // source of truth, not from Cargo.toml.
        let package: serde_json::Value =
            serde_json::from_str(include_str!("../../package.json")).expect("valid package.json");
        let expected = package
            .get("version")
            .and_then(|value| value.as_str())
            .expect("package.json version");
        assert_eq!(app_version(), expected);
        assert_eq!(app_version(), env!("CARGO_PKG_VERSION"));
    }
}

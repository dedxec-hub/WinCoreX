use crate::error::{ApiError, ApiResult};
use crate::powershell::{quote_ps, run_script};
use crate::storage::{CleanupFile, RollbackAction};
use crate::system::extract_json;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::time::Instant;

#[derive(Debug, Clone, Serialize)]
pub struct CleanupOption {
    pub id: String,
    pub label: String,
    pub description: String,
    pub risk: String,
    pub selected: bool,
    /// True when the option targets a protected location (system folder or
    /// service) and therefore requires elevation. Mirrors [`requires_admin`].
    pub requires_admin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupResult {
    pub freed_bytes: u64,
    pub removed_files: u64,
    pub skipped_files: u64,
    pub duration_ms: u64,
    pub summary: String,
    /// True when files were moved into the cleanup quarantine instead of being
    /// permanently deleted. In that case the operation is undoable from history.
    pub backup: bool,
}

/// Read-only preview of a single cleanup area: which files would be affected,
/// without deleting, moving or changing anything.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupDryRunItem {
    pub id: String,
    pub paths: Vec<String>,
    pub file_count: u64,
    pub folder_count: u64,
    pub total_size: u64,
    pub locked_count: u64,
    pub missing: bool,
    pub inaccessible: bool,
    pub sample_paths: Vec<String>,
    pub locked_sample: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupDryRun {
    pub items: Vec<CleanupDryRunItem>,
    pub is_admin: bool,
    pub total_files: u64,
    pub total_size: u64,
}

pub const ALL_OPTIONS: [&str; 11] = [
    "temp",
    "windows_temp",
    "prefetch",
    "browser",
    "thumbnail",
    "dns_cache",
    "delivery_optimization",
    "windows_update_cache",
    "recycle_bin",
    "game_cache",
    "windows_logs",
];

/// True when a cleanup option targets a protected location and therefore needs
/// elevation. This is the single source of truth shared by the backend
/// [`perform`] gate and the option metadata surfaced to the UI.
pub fn requires_admin(id: &str) -> bool {
    matches!(
        id,
        "windows_update_cache" | "delivery_optimization" | "windows_temp" | "prefetch"
            | "windows_logs"
    )
}

pub fn options() -> Vec<CleanupOption> {
    let defaults = ["temp", "windows_temp", "browser", "thumbnail", "dns_cache"];
    let rows = [
        (
            "temp",
            "Kullanıcı geçici dosyaları",
            "Kullanıcı hesabınızın geçici klasöründeki kullanılmayan dosyaları siler.",
            "safe",
        ),
        (
            "windows_temp",
            "Windows geçici dosyaları",
            "Windows\\Temp klasöründeki geçici dosyaları siler. Bazı dosyalar kullanımda olduğu için atlanabilir.",
            "safe",
        ),
        (
            "prefetch",
            "Ön yükleme verileri",
            "Windows ön yükleme dosyalarını temizler. İlk açılış kısa süre yavaşlayabilir.",
            "safe",
        ),
        (
            "browser",
            "Tarayıcı önbellekleri",
            "Edge, Chrome, Brave ve Firefox önbelleklerini temizler. Parolalar, çerezler ve oturumlar korunur.",
            "safe",
        ),
        (
            "thumbnail",
            "Küçük resim önbelleği",
            "Dosya gezgini küçük resim önbelleğini yeniler. Kişisel dosyalar silinmez.",
            "safe",
        ),
        (
            "dns_cache",
            "DNS önbelleği",
            "DNS çözümleyici önbelleğini temizler; eski adres kayıtları yenilenir.",
            "safe",
        ),
        (
            "delivery_optimization",
            "Teslimat iyileştirme önbelleği",
            "Windows Update teslimat iyileştirme önbelleğini temizler. Yönetici izni gerekir.",
            "attention",
        ),
        (
            "windows_update_cache",
            "Windows Update önbelleği",
            "İndirilmiş güncelleme dosyalarını temizler. Windows Update hizmeti kısa süre durdurulur ve yeniden başlatılır.",
            "attention",
        ),
        (
            "recycle_bin",
            "Geri dönüşüm kutusu",
            "Geri dönüşüm kutusundaki tüm öğeleri kalıcı olarak siler. Bu işlem geri alınamaz.",
            "attention",
        ),
        (
            "game_cache",
            "Oyun istemcisi önbellekleri",
            "Tencent GameLoop ve WeGame istemcilerinin yalnızca cache, log ve temp klasörlerini temizler. Oyun dosyaları, ayarlar ve indirmeler korunur.",
            "safe",
        ),
        (
            "windows_logs",
            "Windows günlükleri",
            "Windows\\Logs altında 7 günden eski günlük dosyalarını (.log/.etl) temizler; CBS\\Persist ve Panther klasörleri hariç tutulur. Yönetici izni gerekir.",
            "attention",
        ),
    ];
    rows.iter()
        .map(|(id, label, description, risk)| CleanupOption {
            id: id.to_string(),
            label: label.to_string(),
            description: description.to_string(),
            risk: risk.to_string(),
            selected: defaults.contains(id),
            requires_admin: requires_admin(id),
        })
        .collect()
}

fn validated_ids(ids: &[String]) -> ApiResult<Vec<String>> {
    let mut result = Vec::new();
    for id in ids {
        if !ALL_OPTIONS.contains(&id.as_str()) {
            return Err(ApiError::validation(
                "Bilinmeyen temizlik seçeneği istendi.",
            ));
        }
        if !result.contains(id) {
            result.push(id.clone());
        }
    }
    if result.is_empty() {
        return Err(ApiError::validation("En az bir temizlik seçeneği seçin."));
    }
    Ok(result)
}

/// Encode the option list as a JSON array inside a single-quoted PowerShell
/// literal. `quote_ps` doubles single quotes, so the payload can never break
/// out of the literal even if a future caller forgets to validate the ids.
///
/// Windows PowerShell 5.1 writes a deserialized array as a single object, so
/// `@(ConvertFrom-Json ...)` would produce one nested array element and the
/// per-option branches would never match. Piping through `ForEach-Object`
/// enumerates the elements as intended.
fn ps_json_array(ids: &[String]) -> String {
    let json = serde_json::to_string(ids).unwrap_or_else(|_| "[]".to_string());
    format!(
        "ConvertFrom-Json {} | ForEach-Object {{ $_ }}",
        quote_ps(&json)
    )
}

fn cleanup_script(ids: &[String], backup_root: Option<&str>) -> String {
    let backup_init = match backup_root {
        Some(root) => format!(
            "$script:backupRoot = {}\n$script:backupEntries = @()\n",
            quote_ps(root)
        ),
        None => "$script:backupRoot = ''\n$script:backupEntries = @()\n".to_string(),
    };
    format!(
        r#"
$script:freed = [int64]0
$script:removed = 0
$script:skipped = 0
$script:recycleSize = [int64]0
$script:recycleCount = 0
$script:recycleCleared = $false
{backup_init}
$excludePatterns = @("$env:TEMP\wincorex-elevated-*", "$env:TEMP\WinCoreX-*")
function Clear-WinCoreFolder {{
  param([string]$Path, [string]$Filter = '*', [switch]$NoRecurse)
  if ([string]::IsNullOrWhiteSpace($Path)) {{ return }}
  if (-not (Test-Path -LiteralPath $Path -ErrorAction SilentlyContinue)) {{ return }}
  $items = @()
  if ($NoRecurse) {{
    $items = @(Get-ChildItem -LiteralPath $Path -File -Force -Filter $Filter -ErrorAction SilentlyContinue)
  }} else {{
    $items = @(Get-ChildItem -LiteralPath $Path -File -Force -Recurse -ErrorAction SilentlyContinue | Where-Object {{ $Filter -eq '*' -or $_.Name -like $Filter }})
  }}
  foreach ($item in $items) {{
    $skip = $false
    foreach ($pattern in $excludePatterns) {{
      if ($item.FullName -like $pattern) {{ $skip = $true; break }}
    }}
    if ($skip) {{ continue }}
    try {{
      $size = [int64]$item.Length
      if ($script:backupRoot) {{
        $rel = $item.FullName -replace ':', '' -replace '[\\/]+', '\'
        $dest = Join-Path $script:backupRoot $rel
        $destDir = Split-Path -Parent $dest
        if ($destDir) {{ New-Item -ItemType Directory -Path $destDir -Force | Out-Null }}
        Move-Item -LiteralPath $item.FullName -Destination $dest -Force -ErrorAction Stop
        $script:backupEntries += [pscustomobject]@{{ original = $item.FullName; backup = $dest }}
      }} else {{
        Remove-Item -LiteralPath $item.FullName -Force -ErrorAction Stop
      }}
      $script:freed += $size
      $script:removed += 1
    }} catch {{
      $script:skipped += 1
    }}
  }}
}}
function Clear-WinCoreBrowserCache {{
  param([string]$Root)
  if (-not (Test-Path -LiteralPath $Root -ErrorAction SilentlyContinue)) {{ return }}
  $profiles = @(Get-ChildItem -LiteralPath $Root -Directory -Force -ErrorAction SilentlyContinue | Where-Object {{ $_.Name -eq 'Default' -or $_.Name -like 'Profile*' }})
  foreach ($profile in $profiles) {{
    foreach ($relative in @('Cache', 'Code Cache', 'GPUCache', 'DawnCache', 'DawnGraphiteCache', 'DawnWebGPUCache', 'Service Worker\CacheStorage')) {{
      Clear-WinCoreFolder (Join-Path $profile.FullName $relative)
    }}
  }}
}}
function Clear-WinCoreWindowsLogs {{
  param([string]$Path)
  if ([string]::IsNullOrWhiteSpace($Path)) {{ return }}
  if (-not (Test-Path -LiteralPath $Path -ErrorAction SilentlyContinue)) {{ return }}
  $cutoff = (Get-Date).AddDays(-7)
  $items = @(Get-ChildItem -LiteralPath $Path -File -Force -Recurse -ErrorAction SilentlyContinue | Where-Object {{
    ($_.Name -like '*.log' -or $_.Name -like '*.etl') -and $_.LastWriteTime -lt $cutoff -and $_.FullName -notlike '*\CBS\Persist*' -and $_.FullName -notlike '*\Panther\*'
  }})
  foreach ($item in $items) {{
    $skip = $false
    foreach ($pattern in $excludePatterns) {{
      if ($item.FullName -like $pattern) {{ $skip = $true; break }}
    }}
    if ($skip) {{ continue }}
    try {{
      $size = [int64]$item.Length
      if ($script:backupRoot) {{
        $rel = $item.FullName -replace ':', '' -replace '[\\/]+', '\'
        $dest = Join-Path $script:backupRoot $rel
        $destDir = Split-Path -Parent $dest
        if ($destDir) {{ New-Item -ItemType Directory -Path $destDir -Force | Out-Null }}
        Move-Item -LiteralPath $item.FullName -Destination $dest -Force -ErrorAction Stop
        $script:backupEntries += [pscustomobject]@{{ original = $item.FullName; backup = $dest }}
      }} else {{
        Remove-Item -LiteralPath $item.FullName -Force -ErrorAction Stop
      }}
      $script:freed += $size
      $script:removed += 1
    }} catch {{
      $script:skipped += 1
    }}
  }}
}}
$options = @({options})
if ($options -contains 'temp') {{ Clear-WinCoreFolder $env:TEMP }}
if ($options -contains 'windows_temp') {{ Clear-WinCoreFolder (Join-Path $env:SystemRoot 'Temp') }}
if ($options -contains 'prefetch') {{ Clear-WinCoreFolder (Join-Path $env:SystemRoot 'Prefetch') '*.pf' -NoRecurse }}
if ($options -contains 'browser') {{
  Clear-WinCoreBrowserCache (Join-Path $env:LOCALAPPDATA 'Microsoft\Edge\User Data')
  Clear-WinCoreBrowserCache (Join-Path $env:LOCALAPPDATA 'Google\Chrome\User Data')
  Clear-WinCoreBrowserCache (Join-Path $env:LOCALAPPDATA 'BraveSoftware\Brave-Browser\User Data')
  $firefoxRoot = Join-Path $env:LOCALAPPDATA 'Mozilla\Firefox\Profiles'
  if (Test-Path -LiteralPath $firefoxRoot -ErrorAction SilentlyContinue) {{
    foreach ($profile in @(Get-ChildItem -LiteralPath $firefoxRoot -Directory -Force -ErrorAction SilentlyContinue)) {{
      Clear-WinCoreFolder (Join-Path $profile.FullName 'cache2')
    }}
  }}
}}
if ($options -contains 'thumbnail') {{
  Clear-WinCoreFolder (Join-Path $env:LOCALAPPDATA 'Microsoft\Windows\Explorer') 'thumbcache_*.db' -NoRecurse
}}
if ($options -contains 'dns_cache') {{
  try {{ ipconfig.exe /flushdns | Out-Null }} catch {{ $script:skipped += 1 }}
}}
if ($options -contains 'delivery_optimization') {{
  $delivery = Join-Path $env:SystemRoot 'ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache'
  Clear-WinCoreFolder $delivery
}}
if ($options -contains 'windows_update_cache') {{
  $wuauWasRunning = $false
  $bitsWasRunning = $false
  try {{ $wuauWasRunning = (Get-Service -Name wuauserv -ErrorAction Stop).Status -eq 'Running' }} catch {{}}
  try {{ $bitsWasRunning = (Get-Service -Name bits -ErrorAction Stop).Status -eq 'Running' }} catch {{}}
  try {{
    if ($wuauWasRunning) {{ try {{ Stop-Service -Name wuauserv -Force -ErrorAction Stop }} catch {{}} }}
    if ($bitsWasRunning) {{ try {{ Stop-Service -Name bits -Force -ErrorAction Stop }} catch {{}} }}
    Start-Sleep -Milliseconds 400
    Clear-WinCoreFolder (Join-Path $env:SystemRoot 'SoftwareDistribution\Download')
  }} finally {{
    if ($wuauWasRunning) {{ try {{ Start-Service -Name wuauserv -ErrorAction SilentlyContinue }} catch {{}} }}
    if ($bitsWasRunning) {{ try {{ Start-Service -Name bits -ErrorAction SilentlyContinue }} catch {{}} }}
  }}
}}
if ($options -contains 'recycle_bin') {{
  try {{
    $shell = New-Object -ComObject Shell.Application
    $recycle = $shell.NameSpace(10)
    foreach ($item in @($recycle.Items())) {{
      try {{
        $script:recycleSize += [int64]$item.Size
        $script:recycleCount += 1
      }} catch {{}}
    }}
  }} catch {{}}
  try {{ Clear-RecycleBin -Force -ErrorAction Stop; $script:recycleCleared = $true }} catch {{}}
}}
if ($options -contains 'game_cache') {{
  $gameRoots = @(
    (Join-Path $env:LOCALAPPDATA 'Tencent'),
    (Join-Path $env:APPDATA 'Tencent')
  )
  foreach ($gameRoot in $gameRoots) {{
    foreach ($relative in @(
      'GameLoop\cache',
      'GameLoop\logs',
      'GameLoop\temp',
      'WeGame\cache',
      'WeGame\logs',
      'WeGame\temp',
      'TxGameAssistant\cache',
      'TxGameAssistant\logs',
      'TxGameAssistant\temp'
    )) {{
      Clear-WinCoreFolder (Join-Path $gameRoot $relative)
    }}
  }}
  foreach ($tempRoot in @(
    (Join-Path $env:TEMP 'Tencent'),
    (Join-Path $env:TEMP 'GameLoop'),
    (Join-Path $env:TEMP 'TxGameAssistant')
  )) {{
    Clear-WinCoreFolder $tempRoot
  }}
}}
if ($options -contains 'windows_logs') {{ Clear-WinCoreWindowsLogs (Join-Path $env:SystemRoot 'Logs') }}
$payload = [ordered]@{{
  freed_bytes = [int64]$script:freed
  removed_files = [int64]$script:removed
  skipped_files = [int64]$script:skipped
}}
if ($script:backupRoot) {{
  $payload['entries'] = @($script:backupEntries)
}}
if ($options -contains 'recycle_bin') {{
  $payload['recycle_size'] = [int64]$script:recycleSize
  $payload['recycle_count'] = [int64]$script:recycleCount
  $payload['recycle_cleared'] = [bool]$script:recycleCleared
}}
[pscustomobject]$payload | ConvertTo-Json -Depth 5 -Compress
"#,
        backup_init = backup_init,
        options = ps_json_array(ids)
    )
}

fn dry_run_script(ids: &[String]) -> String {
    format!(
        r#"
$ErrorActionPreference = 'Stop'
$excludePatterns = @("$env:TEMP\wincorex-elevated-*", "$env:TEMP\WinCoreX-*")
function Test-WinCoreLocked {{
  param([string]$Path)
  try {{
    $stream = [System.IO.File]::Open($Path, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, [System.IO.FileShare]::None)
    $stream.Close()
    return $false
  }} catch {{ return $true }}
}}
function New-WinCoreDryRunState {{
  $script:fileCount = 0
  $script:folderCount = 0
  $script:totalSize = [int64]0
  $script:lockedCount = 0
  $script:missing = $false
  $script:inaccessible = $false
  $script:sample = @()
  $script:lockedSample = @()
}}
function Add-WinCoreDryRunFile {{
  param([object]$Item)
  $script:fileCount += 1
  $script:totalSize += [int64]$Item.Length
  if ($script:sample.Count -lt 20) {{ $script:sample += $Item.FullName }}
  if (Test-WinCoreLocked $Item.FullName) {{
    $script:lockedCount += 1
    if ($script:lockedSample.Count -lt 10) {{ $script:lockedSample += $Item.FullName }}
  }}
}}
function Get-WinCoreDryRunFolder {{
  param([string]$Path, [string]$Filter = '*', [switch]$NoRecurse)
  if ([string]::IsNullOrWhiteSpace($Path)) {{ return }}
  if (-not (Test-Path -LiteralPath $Path -ErrorAction SilentlyContinue)) {{ $script:missing = $true; return }}
  $items = @()
  try {{
    if ($NoRecurse) {{
      $items = @(Get-ChildItem -LiteralPath $Path -File -Force -Filter $Filter -ErrorAction Stop)
    }} else {{
      $all = @(Get-ChildItem -LiteralPath $Path -Force -Recurse -ErrorAction Stop)
      $script:folderCount += @($all | Where-Object {{ $_.PSIsContainer }}).Count
      $items = @($all | Where-Object {{ -not $_.PSIsContainer -and ($Filter -eq '*' -or $_.Name -like $Filter) }})
    }}
  }} catch {{
    $script:inaccessible = $true
    return
  }}
  foreach ($item in $items) {{
    $skip = $false
    foreach ($pattern in $excludePatterns) {{
      if ($item.FullName -like $pattern) {{ $skip = $true; break }}
    }}
    if ($skip) {{ continue }}
    Add-WinCoreDryRunFile $item
  }}
}}
function Get-WinCoreDryRunBrowser {{
  param([string]$Root)
  if (-not (Test-Path -LiteralPath $Root -ErrorAction SilentlyContinue)) {{ return }}
  $profiles = @(Get-ChildItem -LiteralPath $Root -Directory -Force -ErrorAction SilentlyContinue | Where-Object {{ $_.Name -eq 'Default' -or $_.Name -like 'Profile*' }})
  foreach ($profile in $profiles) {{
    foreach ($relative in @('Cache','Code Cache','GPUCache','DawnCache','DawnGraphiteCache','DawnWebGPUCache','Service Worker\CacheStorage')) {{
      Get-WinCoreDryRunFolder (Join-Path $profile.FullName $relative)
    }}
  }}
}}
function Get-WinCoreDryRunWindowsLogs {{
  param([string]$Path)
  if ([string]::IsNullOrWhiteSpace($Path)) {{ return }}
  if (-not (Test-Path -LiteralPath $Path -ErrorAction SilentlyContinue)) {{ $script:missing = $true; return }}
  $cutoff = (Get-Date).AddDays(-7)
  $items = @()
  try {{
    $all = @(Get-ChildItem -LiteralPath $Path -Force -Recurse -ErrorAction Stop)
    $script:folderCount += @($all | Where-Object {{ $_.PSIsContainer }}).Count
    $items = @($all | Where-Object {{ -not $_.PSIsContainer -and ($_.Name -like '*.log' -or $_.Name -like '*.etl') -and $_.LastWriteTime -lt $cutoff -and $_.FullName -notlike '*\CBS\Persist*' -and $_.FullName -notlike '*\Panther\*' }})
  }} catch {{
    $script:inaccessible = $true
    return
  }}
  foreach ($item in $items) {{
    $skip = $false
    foreach ($pattern in $excludePatterns) {{
      if ($item.FullName -like $pattern) {{ $skip = $true; break }}
    }}
    if ($skip) {{ continue }}
    Add-WinCoreDryRunFile $item
  }}
}}
function Get-WinCoreDryRunRecycle {{
  try {{
    $shell = New-Object -ComObject Shell.Application
    $recycle = $shell.NameSpace(10)
    foreach ($item in @($recycle.Items())) {{
      try {{
        $script:fileCount += 1
        $script:totalSize += [int64]$item.Size
        if ($script:sample.Count -lt 20) {{ $script:sample += ([string]$item.Name) }}
      }} catch {{}}
    }}
  }} catch {{}}
}}
$options = @({options})
$results = @()
foreach ($opt in $options) {{
  New-WinCoreDryRunState
  $paths = @()
  if ($opt -eq 'temp') {{
    $paths += $env:TEMP
    Get-WinCoreDryRunFolder $env:TEMP
  }} elseif ($opt -eq 'windows_temp') {{
    $p = Join-Path $env:SystemRoot 'Temp'
    $paths += $p
    Get-WinCoreDryRunFolder $p
  }} elseif ($opt -eq 'prefetch') {{
    $p = Join-Path $env:SystemRoot 'Prefetch'
    $paths += $p
    Get-WinCoreDryRunFolder $p '*.pf' -NoRecurse
  }} elseif ($opt -eq 'browser') {{
    Get-WinCoreDryRunBrowser (Join-Path $env:LOCALAPPDATA 'Microsoft\Edge\User Data')
    Get-WinCoreDryRunBrowser (Join-Path $env:LOCALAPPDATA 'Google\Chrome\User Data')
    Get-WinCoreDryRunBrowser (Join-Path $env:LOCALAPPDATA 'BraveSoftware\Brave-Browser\User Data')
    $ff = Join-Path $env:LOCALAPPDATA 'Mozilla\Firefox\Profiles'
    if (Test-Path -LiteralPath $ff -ErrorAction SilentlyContinue) {{
      foreach ($profile in @(Get-ChildItem -LiteralPath $ff -Directory -Force -ErrorAction SilentlyContinue)) {{
        Get-WinCoreDryRunFolder (Join-Path $profile.FullName 'cache2')
      }}
    }}
    $paths += 'Edge/Chrome/Brave/Firefox cache'
  }} elseif ($opt -eq 'thumbnail') {{
    $p = Join-Path $env:LOCALAPPDATA 'Microsoft\Windows\Explorer'
    $paths += $p
    Get-WinCoreDryRunFolder $p 'thumbcache_*.db' -NoRecurse
  }} elseif ($opt -eq 'dns_cache') {{
    $paths += 'ipconfig /flushdns'
  }} elseif ($opt -eq 'delivery_optimization') {{
    $p = Join-Path $env:SystemRoot 'ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache'
    $paths += $p
    Get-WinCoreDryRunFolder $p
  }} elseif ($opt -eq 'windows_update_cache') {{
    $p = Join-Path $env:SystemRoot 'SoftwareDistribution\Download'
    $paths += $p
    Get-WinCoreDryRunFolder $p
  }} elseif ($opt -eq 'recycle_bin') {{
    $paths += 'Recycle Bin'
    Get-WinCoreDryRunRecycle
  }} elseif ($opt -eq 'game_cache') {{
    foreach ($root in @((Join-Path $env:LOCALAPPDATA 'Tencent'), (Join-Path $env:APPDATA 'Tencent'))) {{
      foreach ($relative in @('GameLoop\cache','GameLoop\logs','GameLoop\temp','WeGame\cache','WeGame\logs','WeGame\temp','TxGameAssistant\cache','TxGameAssistant\logs','TxGameAssistant\temp')) {{
        Get-WinCoreDryRunFolder (Join-Path $root $relative)
      }}
    }}
    foreach ($tempRoot in @((Join-Path $env:TEMP 'Tencent'), (Join-Path $env:TEMP 'GameLoop'), (Join-Path $env:TEMP 'TxGameAssistant'))) {{
      Get-WinCoreDryRunFolder $tempRoot
    }}
    $paths += 'Tencent GameLoop/WeGame cache'
  }} elseif ($opt -eq 'windows_logs') {{
    $p = Join-Path $env:SystemRoot 'Logs'
    $paths += $p
    Get-WinCoreDryRunWindowsLogs $p
  }}
  $results += [pscustomobject]@{{
    id = $opt
    paths = @($paths)
    file_count = [int64]$script:fileCount
    folder_count = [int64]$script:folderCount
    total_size = [int64]$script:totalSize
    locked_count = [int64]$script:lockedCount
    missing = [bool]$script:missing
    inaccessible = [bool]$script:inaccessible
    sample_paths = @($script:sample)
    locked_sample = @($script:lockedSample)
  }}
}}
$results | ConvertTo-Json -Depth 5 -Compress
"#,
        options = ps_json_array(ids)
    )
}

pub fn perform(
    ids: &[String],
    backup: bool,
    backup_dir: Option<&Path>,
    language: &str,
    acknowledge_irreversible: bool,
) -> ApiResult<(CleanupResult, Option<RollbackAction>)> {
    let ids = validated_ids(ids)?;
    let includes_recycle = ids.iter().any(|id| id == "recycle_bin");

    // The Recycle Bin is emptied through the shell and its contents cannot be
    // reconstructed, so it must never be presented as a backup-capable action.
    if includes_recycle && backup {
        return Err(ApiError::validation(
            "Geri dönüşüm kutusu kalıcı olarak silindiği için yedeklenemez. Yedekleme olmadan devam etmek için açık onay verin veya geri dönüşüm kutusunu seçimden çıkarın.",
        ));
    }
    if includes_recycle && !acknowledge_irreversible {
        return Err(ApiError::validation(
            "Geri dönüşüm kutusu kalıcı olarak silinir. Devam etmek için açık onay gerekir.",
        ));
    }
    if backup && backup_dir.is_none() {
        return Err(ApiError::new(
            "backup_error",
            "Yedekleme için hedef klasör belirtilmedi.",
        ));
    }
    if let Some(dir) = backup_dir {
        std::fs::create_dir_all(dir).map_err(|error| ApiError::io(error.to_string()))?;
    }

    let admin_required = ids.iter().any(|id| requires_admin(id));
    let started = Instant::now();
    let backup_root = backup_dir.map(|path| path.to_string_lossy().to_string());
    let script = cleanup_script(&ids, backup_root.as_deref());

    let restore_on_error = |root: Option<&str>, dir: Option<&Path>| {
        if let (Some(root), Some(dir)) = (root, dir) {
            // Only restore when files were actually quarantined. When the
            // elevated script never ran (for example because UAC was
            // cancelled) the backup folder is empty: drop it without triggering
            // a second elevation.
            if dir_has_files(dir) {
                if let Some(parent) = dir.parent() {
                    let _ = restore_files(root, parent);
                }
            } else {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
    };

    let output = match run_script(&script, admin_required, 900) {
        Ok(output) => output,
        Err(error) => {
            restore_on_error(backup_root.as_deref(), backup_dir);
            return Err(error);
        }
    };
    let value: Value = match extract_json(&output).and_then(|json| {
        serde_json::from_str(&json).map_err(|error| {
            ApiError::new("parse_error", "Temizlik sonucu okunamadı.")
                .with_detail(error.to_string())
        })
    }) {
        Ok(value) => value,
        Err(error) => {
            restore_on_error(backup_root.as_deref(), backup_dir);
            return Err(error);
        }
    };

    let mut freed_bytes = value
        .get("freed_bytes")
        .and_then(|item| item.as_u64())
        .unwrap_or(0);
    let mut removed_files = value
        .get("removed_files")
        .and_then(|item| item.as_u64())
        .unwrap_or(0);
    let mut skipped_files = value
        .get("skipped_files")
        .and_then(|item| item.as_u64())
        .unwrap_or(0);

    // Recycle Bin counters are applied only after a successful clear; a failed
    // clear reports a single skipped item and never inflates removed/freed.
    if let Some(cleared) = value.get("recycle_cleared").and_then(|item| item.as_bool()) {
        let count = value
            .get("recycle_count")
            .and_then(|item| item.as_u64())
            .unwrap_or(0);
        let size = value
            .get("recycle_size")
            .and_then(|item| item.as_u64())
            .unwrap_or(0);
        let (recycle_removed, recycle_freed, recycle_skipped) =
            recycle_accounting(cleared, count, size);
        removed_files += recycle_removed;
        freed_bytes += recycle_freed;
        skipped_files += recycle_skipped;
    }

    let entries = parse_cleanup_entries(&value);

    let rollback = if backup && !entries.is_empty() {
        Some(RollbackAction::CleanupFiles {
            root: backup_root.clone().unwrap_or_default(),
            count: entries.len(),
        })
    } else {
        // Nothing was quarantined (or no backup was requested): remove the
        // empty backup folder so it does not linger.
        if let Some(dir) = backup_dir {
            let _ = std::fs::remove_dir_all(dir);
        }
        None
    };

    let duration_ms = started.elapsed().as_millis() as u64;
    let summary = match (backup, language) {
        (true, "en") => format!("{removed_files} files moved to backup, {skipped_files} skipped."),
        (true, _) => {
            format!("{removed_files} dosya yedeğe taşındı, {skipped_files} dosya atlandı.")
        }
        (false, "en") => format!("{removed_files} files removed, {skipped_files} skipped."),
        (false, _) => format!("{removed_files} dosya silindi, {skipped_files} dosya atlandı."),
    };
    Ok((
        CleanupResult {
            freed_bytes,
            removed_files,
            skipped_files,
            duration_ms,
            summary,
            backup,
        },
        rollback,
    ))
}

fn parse_cleanup_entries(value: &Value) -> Vec<CleanupFile> {
    let Some(raw) = value.get("entries") else {
        return Vec::new();
    };
    let items: Vec<&Value> = match raw {
        Value::Array(values) => values.iter().collect(),
        Value::Object(_) => vec![raw],
        _ => Vec::new(),
    };
    items
        .into_iter()
        .filter_map(|item| {
            let original = item.get("original")?.as_str()?.trim();
            let backup = item.get("backup")?.as_str()?.trim();
            if original.is_empty() || backup.is_empty() {
                return None;
            }
            Some(CleanupFile {
                original: original.to_string(),
                backup: backup.to_string(),
            })
        })
        .collect()
}

fn dir_has_files(path: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(path) else {
        return false;
    };
    for entry in entries.flatten() {
        let entry_path = entry.path();
        if entry_path.is_dir() {
            if dir_has_files(&entry_path) {
                return true;
            }
        } else {
            return true;
        }
    }
    false
}

/// Mirrors the PowerShell mapping that moves a file into the quarantine:
/// the drive colon is removed and separators are normalized to backslashes.
#[cfg(test)]
fn quarantine_relative_path(absolute: &str) -> String {
    absolute.replace(':', "").replace(['\\', '/'], "\\")
}

/// Returns the original absolute path for a quarantine-relative path
/// (`<drive>\<rest>`), or `None` when it lacks a drive component. This is the
/// exact inverse of [`quarantine_relative_path`] and mirrors the PowerShell
/// restore that skips entries without a drive.
#[cfg(test)]
fn original_from_relative(relative: &str) -> Option<String> {
    let parts: Vec<&str> = relative
        .split(['\\', '/'])
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() < 2 {
        return None;
    }
    let drive = parts[0];
    let rest = parts[1..].join("\\");
    Some(format!("{drive}:\\{rest}"))
}

/// Mirrors the PowerShell restore that reconstructs the original absolute path
/// from a quarantine-relative path (`<drive>\<rest>`). Entries without a drive
/// component are returned unchanged (they are skipped by the restore).
#[cfg(test)]
fn restore_original_path(relative: &str) -> String {
    original_from_relative(relative).unwrap_or_else(|| relative.to_string())
}

/// Collects every file under `dir` (recursively) into `out`.
#[cfg(test)]
fn collect_quarantine_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_quarantine_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// Removes empty directories under `dir` (and `dir` itself if empty).
#[cfg(test)]
fn remove_empty_dirs(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            remove_empty_dirs(&path);
            let _ = std::fs::remove_dir(&path);
        }
    }
}

/// Moves a single file into the quarantine using the same deterministic path
/// mapping as the PowerShell cleanup (`<root>\<drive>\<rest>`).
#[cfg(test)]
fn quarantine_move(source: &Path, backup_root: &Path) -> std::io::Result<std::path::PathBuf> {
    let relative = quarantine_relative_path(&source.to_string_lossy());
    let dest = backup_root.join(&relative);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::rename(source, &dest)?;
    Ok(dest)
}

/// Pure-Rust mirror of the PowerShell restore: moves every file under `root`
/// back to its reconstructed original path, never overwrites an existing file,
/// skips entries without a drive component, and removes emptied directories.
/// Returns `(restored, skipped)`.
#[cfg(test)]
fn restore_quarantine(root: &Path) -> std::io::Result<(u64, u64)> {
    let mut files = Vec::new();
    collect_quarantine_files(root, &mut files);
    let mut restored = 0u64;
    let mut skipped = 0u64;
    for file in files {
        let rel = match file.strip_prefix(root) {
            Ok(rel) => rel.to_string_lossy().to_string(),
            Err(_) => {
                skipped += 1;
                continue;
            }
        };
        let Some(original) = original_from_relative(&rel) else {
            skipped += 1;
            continue;
        };
        let original_path = Path::new(&original);
        if original_path.exists() {
            skipped += 1;
            continue;
        }
        if let Some(parent) = original_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        match std::fs::rename(&file, original_path) {
            Ok(()) => restored += 1,
            Err(_) => skipped += 1,
        }
    }
    remove_empty_dirs(root);
    Ok((restored, skipped))
}

/// Recycle Bin accounting: `removed`/`freed` are only reported after a
/// successful `Clear-RecycleBin`; a failed clear reports exactly one skipped
/// item and never inflates the counters.
fn recycle_accounting(cleared: bool, count: u64, size: u64) -> (u64, u64, u64) {
    if cleared {
        (count, size, 0)
    } else {
        (0, 0, 1)
    }
}

/// Mirrors the PowerShell decision of which services to restart after clearing
/// the update cache: only services that were running beforehand are restarted,
/// so a service that was already stopped is never silently started.
#[cfg(test)]
fn services_to_restart(wuau_was_running: bool, bits_was_running: bool) -> Vec<&'static str> {
    let mut services = Vec::new();
    if wuau_was_running {
        services.push("wuauserv");
    }
    if bits_was_running {
        services.push("bits");
    }
    services
}

/// Mirrors the PowerShell `Clear-WinCoreFolder` accounting: each item is a
/// `(size, succeeded)` pair. Successful items contribute their size to `freed`
/// and increment `removed`; failed items (locked, inaccessible or otherwise
/// skipped) only increment `skipped` and never count as removed or freed.
#[cfg(test)]
fn cleanup_accounting(items: &[(u64, bool)]) -> (u64, u64, u64) {
    let mut freed = 0u64;
    let mut removed = 0u64;
    let mut skipped = 0u64;
    for (size, ok) in items {
        if *ok {
            freed = freed.saturating_add(*size);
            removed += 1;
        } else {
            skipped += 1;
        }
    }
    (freed, removed, skipped)
}

/// Moves every quarantined file back to its original absolute path. Files whose
/// original path already exists are left in the quarantine instead of being
/// overwritten. The backup root must live inside the application backup folder.
pub fn restore_files(root: &str, backups_dir: &Path) -> ApiResult<String> {
    let root_path = Path::new(root);
    if !root_path.is_dir() {
        return Err(ApiError::new(
            "invalid_backup",
            "Temizlik yedeği bulunamadı veya zaten geri yüklenmiş.",
        ));
    }
    let root_canon = root_path
        .canonicalize()
        .map_err(|error| ApiError::new("invalid_backup", error.to_string()))?;
    let backups_canon = backups_dir
        .canonicalize()
        .map_err(|error| ApiError::new("invalid_backup", error.to_string()))?;
    if !root_canon.starts_with(&backups_canon) {
        return Err(ApiError::new(
            "invalid_backup",
            "Temizlik yedeği güvenli yedekleme dizininin dışında.",
        ));
    }

    let root_text = root_canon.to_string_lossy().to_string();
    let script = format!(
        r#"
$root = {root}
$rootFull = [IO.Path]::GetFullPath($root)
$restored = 0
$skipped = 0
$items = @(Get-ChildItem -LiteralPath $rootFull -Recurse -File -Force -ErrorAction SilentlyContinue)
foreach ($item in $items) {{
  $rel = $item.FullName.Substring($rootFull.Length).TrimStart('\','/')
  $parts = @($rel -split '[\\/]')
  if ($parts.Count -lt 2) {{ $skipped += 1; continue }}
  $drive = $parts[0]
  $rest = ($parts[1..($parts.Count - 1)]) -join '\'
  $original = $drive + ':\' + $rest
  if (Test-Path -LiteralPath $original) {{ $skipped += 1; continue }}
  $parent = Split-Path -Parent $original
  if ($parent -and -not (Test-Path -LiteralPath $parent)) {{ New-Item -ItemType Directory -Path $parent -Force | Out-Null }}
  try {{
    Move-Item -LiteralPath $item.FullName -Destination $original -Force -ErrorAction Stop
    $restored += 1
  }} catch {{ $skipped += 1 }}
}}
"restored=$restored skipped=$skipped"
"#,
        root = quote_ps(&root_text)
    );
    let output = run_script(&script, true, 600)?;

    // Keep the quarantine only if some files could not be restored (for
    // example because a newer file already exists at the original path).
    if !dir_has_files(&root_canon) {
        let _ = std::fs::remove_dir_all(&root_canon);
    }
    Ok(output)
}

#[derive(Debug, Clone, Deserialize)]
struct RawDryRunItem {
    id: String,
    #[serde(default)]
    paths: Vec<String>,
    #[serde(default)]
    file_count: u64,
    #[serde(default)]
    folder_count: u64,
    #[serde(default)]
    total_size: u64,
    #[serde(default)]
    locked_count: u64,
    #[serde(default)]
    missing: bool,
    #[serde(default)]
    inaccessible: bool,
    #[serde(default)]
    sample_paths: Vec<String>,
    #[serde(default)]
    locked_sample: Vec<String>,
}

/// Enumerates, without modifying anything, the files that a cleanup would
/// target. Returns per-area counts, sizes, and classification of missing,
/// inaccessible and in-use items.
pub fn dry_run(ids: &[String]) -> ApiResult<CleanupDryRun> {
    let ids = validated_ids(ids)?;
    let script = dry_run_script(&ids);
    let output = run_script(&script, false, 300)?;
    let json = extract_json(&output)?;
    let value: Value = serde_json::from_str(&json).map_err(|error| {
        ApiError::new("parse_error", "Temizlik önizlemesi okunamadı.")
            .with_detail(error.to_string())
    })?;
    let raw_items: Vec<&Value> = match &value {
        Value::Array(values) => values.iter().collect(),
        Value::Object(_) => vec![&value],
        _ => Vec::new(),
    };
    let mut total_files = 0u64;
    let mut total_size = 0u64;
    let items = raw_items
        .into_iter()
        .filter_map(|item| serde_json::from_value::<RawDryRunItem>(item.clone()).ok())
        .map(|raw| {
            total_files = total_files.saturating_add(raw.file_count);
            total_size = total_size.saturating_add(raw.total_size);
            CleanupDryRunItem {
                id: raw.id,
                paths: raw.paths,
                file_count: raw.file_count,
                folder_count: raw.folder_count,
                total_size: raw.total_size,
                locked_count: raw.locked_count,
                missing: raw.missing,
                inaccessible: raw.inaccessible,
                sample_paths: raw.sample_paths,
                locked_sample: raw.locked_sample,
            }
        })
        .collect::<Vec<_>>();

    Ok(CleanupDryRun {
        items,
        is_admin: crate::powershell::is_admin(),
        total_files,
        total_size,
    })
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
#[allow(dead_code)]
pub struct SizeSnapshot {
    pub temp: u64,
    pub browser: u64,
    pub thumbnail: u64,
    pub prefetch: u64,
    pub windows_temp: u64,
    pub delivery: u64,
    pub update: u64,
    pub recycle: u64,
    /// Names of targets whose directory exists but could not be enumerated
    /// (for example a system directory read by a non-administrator). A `0`
    /// size combined with a field listed here means "unknown", not "empty".
    pub inaccessible: Vec<String>,
}

fn measure_script() -> String {
    r#"
$script:inaccessible = @()
function Test-WinCoreReadable {
  param([string]$Path)
  if ([string]::IsNullOrWhiteSpace($Path)) { return $true }
  if (-not (Test-Path -LiteralPath $Path -ErrorAction SilentlyContinue)) { return $true }
  try {
    $null = Get-ChildItem -LiteralPath $Path -Force -Recurse -ErrorAction Stop
    return $true
  } catch {
    return $false
  }
}
function Mark-WinCoreInaccessible {
  param([string]$Field, [string]$Path)
  if (-not (Test-WinCoreReadable $Path)) { $script:inaccessible += $Field }
}
function Get-WinCoreBytes {
  param([string]$Path, [string]$Filter = '*')
  if ([string]::IsNullOrWhiteSpace($Path)) { return [int64]0 }
  if (-not (Test-Path -LiteralPath $Path -ErrorAction SilentlyContinue)) { return [int64]0 }
  $items = @(Get-ChildItem -LiteralPath $Path -File -Force -Recurse -ErrorAction SilentlyContinue | Where-Object { $Filter -eq '*' -or $_.Name -like $Filter })
  $sum = ($items | Measure-Object -Property Length -Sum).Sum
  if ($null -eq $sum) { return [int64]0 }
  return [int64]$sum
}
function Get-WinCoreBrowserBytes {
  param([string]$Root)
  if (-not (Test-Path -LiteralPath $Root -ErrorAction SilentlyContinue)) { return [int64]0 }
  $total = [int64]0
  $profiles = @(Get-ChildItem -LiteralPath $Root -Directory -Force -ErrorAction SilentlyContinue | Where-Object { $_.Name -eq 'Default' -or $_.Name -like 'Profile*' })
  foreach ($profile in $profiles) {
    foreach ($relative in @('Cache', 'Code Cache', 'GPUCache', 'DawnCache', 'DawnGraphiteCache', 'DawnWebGPUCache', 'Service Worker\CacheStorage')) {
      $total += (Get-WinCoreBytes (Join-Path $profile.FullName $relative))
    }
  }
  return $total
}
$browser = [int64]0
$browser += (Get-WinCoreBrowserBytes (Join-Path $env:LOCALAPPDATA 'Microsoft\Edge\User Data'))
$browser += (Get-WinCoreBrowserBytes (Join-Path $env:LOCALAPPDATA 'Google\Chrome\User Data'))
$browser += (Get-WinCoreBrowserBytes (Join-Path $env:LOCALAPPDATA 'BraveSoftware\Brave-Browser\User Data'))
$firefoxRoot = Join-Path $env:LOCALAPPDATA 'Mozilla\Firefox\Profiles'
if (Test-Path -LiteralPath $firefoxRoot -ErrorAction SilentlyContinue) {
  foreach ($profile in @(Get-ChildItem -LiteralPath $firefoxRoot -Directory -Force -ErrorAction SilentlyContinue)) {
    $browser += (Get-WinCoreBytes (Join-Path $profile.FullName 'cache2'))
  }
}
$recycle = [int64]0
try {
  $shell = New-Object -ComObject Shell.Application
  $items = @($shell.NameSpace(10).Items())
  foreach ($item in $items) { try { $recycle += [int64]$item.Size } catch {} }
} catch {}
Mark-WinCoreInaccessible 'temp' $env:TEMP
Mark-WinCoreInaccessible 'windows_temp' (Join-Path $env:SystemRoot 'Temp')
Mark-WinCoreInaccessible 'prefetch' (Join-Path $env:SystemRoot 'Prefetch')
Mark-WinCoreInaccessible 'delivery' (Join-Path $env:SystemRoot 'ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache')
Mark-WinCoreInaccessible 'update' (Join-Path $env:SystemRoot 'SoftwareDistribution\Download')
[pscustomobject]@{
  temp = (Get-WinCoreBytes $env:TEMP)
  browser = [int64]$browser
  thumbnail = (Get-WinCoreBytes (Join-Path $env:LOCALAPPDATA 'Microsoft\Windows\Explorer') 'thumbcache_*.db')
  prefetch = (Get-WinCoreBytes (Join-Path $env:SystemRoot 'Prefetch') '*.pf')
  windows_temp = (Get-WinCoreBytes (Join-Path $env:SystemRoot 'Temp'))
  delivery = (Get-WinCoreBytes (Join-Path $env:SystemRoot 'ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache'))
  update = (Get-WinCoreBytes (Join-Path $env:SystemRoot 'SoftwareDistribution\Download'))
  recycle = [int64]$recycle
  inaccessible = @($script:inaccessible)
} | ConvertTo-Json -Compress
"#
    .to_string()
}

pub fn measure() -> SizeSnapshot {
    let script = measure_script();
    match run_script(&script, false, 180) {
        Ok(output) => {
            let parsed = extract_json(&output)
                .ok()
                .and_then(|json| serde_json::from_str::<SizeSnapshot>(&json).ok());
            #[cfg(test)]
            if parsed.is_none() {
                eprintln!("cleanup measure raw output: {output}");
            }
            parsed.unwrap_or_default()
        }
        Err(_error) => {
            #[cfg(test)]
            eprintln!("cleanup measure error: {_error:?}");
            SizeSnapshot::default()
        }
    }
}

#[allow(dead_code)]
pub fn estimate_for(id: &str, sizes: &SizeSnapshot) -> u64 {
    match id {
        "temp" => sizes.temp,
        "browser" => sizes.browser,
        "thumbnail" => sizes.thumbnail,
        "prefetch" => sizes.prefetch,
        "windows_temp" => sizes.windows_temp,
        "delivery_optimization" => sizes.delivery,
        "windows_update_cache" => sizes.update,
        "recycle_bin" => sizes.recycle,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn recycle_bin_cannot_be_backed_up() {
        let ids = vec!["recycle_bin".to_string()];
        let dir =
            std::env::temp_dir().join(format!("wincorex-cleanup-test-{}", uuid::Uuid::new_v4()));
        let error = perform(&ids, true, Some(dir.as_path()), "tr", true)
            .expect_err("backup + recycle bin must be rejected");
        assert_eq!(error.code, "invalid_input");
        assert!(
            !dir.exists(),
            "rejected validation must not create a backup folder"
        );
    }

    #[test]
    fn recycle_bin_requires_explicit_acknowledgement() {
        let ids = vec!["recycle_bin".to_string()];
        let error = perform(&ids, false, None, "tr", false)
            .expect_err("recycle bin without acknowledgement must be rejected");
        assert_eq!(error.code, "invalid_input");
    }

    #[test]
    fn backup_requires_a_target_directory() {
        let ids = vec!["temp".to_string()];
        let error = perform(&ids, true, None, "tr", false)
            .expect_err("backup without a directory must be rejected");
        assert_eq!(error.code, "backup_error");
    }

    #[test]
    fn parse_cleanup_entries_accepts_array_single_and_missing() {
        let array = json!({ "entries": [
            { "original": "C:/Temp/a.txt", "backup": "C:/Backup/C/Temp/a.txt" },
            { "original": "C:/Temp/b.txt", "backup": "C:/Backup/C/Temp/b.txt" }
        ]});
        assert_eq!(parse_cleanup_entries(&array).len(), 2);

        let single = json!({
            "entries": { "original": "C:/Temp/a.txt", "backup": "C:/Backup/a.txt" }
        });
        assert_eq!(parse_cleanup_entries(&single).len(), 1);

        assert!(parse_cleanup_entries(&json!({})).is_empty());

        let malformed = json!({ "entries": [{ "original": "", "backup": "" }] });
        assert!(parse_cleanup_entries(&malformed).is_empty());
    }

    #[test]
    fn restore_rejects_backup_outside_the_backup_directory() {
        let base =
            std::env::temp_dir().join(format!("wincorex-cleanup-guard-{}", uuid::Uuid::new_v4()));
        let backups = base.join("backups");
        let outside = base.join("outside");
        std::fs::create_dir_all(&backups).expect("create backups dir");
        std::fs::create_dir_all(&outside).expect("create outside dir");
        let error = restore_files(&outside.to_string_lossy(), &backups)
            .expect_err("restore outside the backup directory must be rejected");
        assert_eq!(error.code, "invalid_backup");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn validated_ids_rejects_unknown_and_accepts_known() {
        let ok = validated_ids(&["temp".to_string(), "recycle_bin".to_string()])
            .expect("known ids must be accepted");
        assert_eq!(ok, vec!["temp", "recycle_bin"]);

        assert_eq!(
            validated_ids(&["windows_logs".to_string()]).expect("windows_logs must be accepted"),
            vec!["windows_logs"]
        );
        assert!(requires_admin("windows_logs"));

        assert!(validated_ids(&["nonsense".to_string()]).is_err());
        assert!(validated_ids(&["temp".to_string(), "nonsense".to_string()]).is_err());
        assert!(validated_ids(&[]).is_err());

        assert_eq!(
            validated_ids(&["temp".to_string(), "temp".to_string()]).unwrap(),
            vec!["temp"],
            "duplicates must be collapsed"
        );
    }

    #[test]
    fn option_payload_is_json_quoted_and_cannot_break_out() {
        let payload = ps_json_array(&["temp".to_string(), "a'b\nc".to_string()]);
        assert!(payload.starts_with("ConvertFrom-Json '"));
        assert!(payload.ends_with("ForEach-Object { $_ }"));
        assert!(
            payload.contains("''"),
            "single quotes must be doubled: {payload}"
        );
        assert!(
            !payload.contains('\n'),
            "payload must not contain raw newlines: {payload}"
        );

        let script = dry_run_script(&["temp".to_string()]);
        assert!(
            script.contains("ConvertFrom-Json '[\"temp\"]'"),
            "dry-run must parse the JSON option array"
        );
    }

    #[test]
    fn quarantine_path_round_trip_restores_original_paths() {
        for original in [
            r"C:\Users\Name\AppData\Local\Temp\a.tmp",
            r"C:\Windows\Temp\b.tmp",
            r"D:\Data\c.bin",
            r"C:\Temp\file with space.txt",
        ] {
            let relative = quarantine_relative_path(original);
            assert!(
                !relative.contains(':'),
                "quarantine path must not contain ':'"
            );
            let restored = restore_original_path(&relative);
            assert_eq!(restored, original, "round trip must preserve the path");
        }
    }

    #[test]
    fn dir_has_files_detects_empty_and_non_empty() {
        let base =
            std::env::temp_dir().join(format!("wincorex-dirhasfiles-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&base).expect("create dir");
        assert!(!dir_has_files(&base), "empty dir has no files");
        std::fs::write(base.join("x.txt"), b"x").expect("write file");
        assert!(dir_has_files(&base), "dir with a file has files");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn recycle_accounting_counts_only_on_success() {
        assert_eq!(recycle_accounting(true, 5, 100), (5, 100, 0));
        assert_eq!(recycle_accounting(true, 0, 0), (0, 0, 0));
        assert_eq!(
            recycle_accounting(false, 5, 100),
            (0, 0, 1),
            "a failed clear must not report removed/freed"
        );
    }

    #[test]
    fn dry_run_script_is_non_destructive() {
        let ids = ALL_OPTIONS
            .iter()
            .map(|id| id.to_string())
            .collect::<Vec<_>>();
        let script = dry_run_script(&ids);
        assert!(
            script.contains("Get-ChildItem"),
            "dry-run must enumerate files"
        );
        assert!(
            !script.contains("Remove-Item"),
            "dry-run must not delete files"
        );
        assert!(!script.contains("Move-Item"), "dry-run must not move files");
        assert!(
            !script.contains("Clear-RecycleBin"),
            "dry-run must not empty the recycle bin"
        );
        assert!(
            !script.contains("Stop-Service"),
            "dry-run must not touch services"
        );
    }

    #[test]
    fn dry_run_script_covers_all_eleven_options() {
        assert_eq!(ALL_OPTIONS.len(), 11);
        assert!(ALL_OPTIONS.contains(&"windows_logs"));
        for id in ALL_OPTIONS {
            let script = dry_run_script(&[id.to_string()]);
            assert!(
                script.contains(&format!("$opt -eq '{id}'")),
                "dry-run must have a dedicated branch for {id}"
            );
        }
    }

    #[test]
    fn windows_logs_scripts_filter_old_logs_and_exclude_cbs_panther() {
        let dry = dry_run_script(&["windows_logs".to_string()]);
        let clean = cleanup_script(&["windows_logs".to_string()], None);
        for script in [&dry, &clean] {
            assert!(script.contains("AddDays(-7)"), "7-day age filter required");
            assert!(script.contains("*.log"), "log filter required");
            assert!(script.contains("*.etl"), "etl filter required");
            assert!(script.contains(r"CBS\Persist"), "CBS Persist exclusion required");
            assert!(script.contains("Panther"), "Panther exclusion required");
            assert!(
                script.contains("Join-Path $env:SystemRoot 'Logs'"),
                "fixed Logs root required"
            );
        }
        assert!(dry.contains("$opt -eq 'windows_logs'"));
        assert!(clean.contains("windows_logs"));
        // Browser cache coverage: every profile, cache folders only.
        for script in [&dry, &clean] {
            assert!(script.contains("'DawnCache'"), "DawnCache must be scanned");
            assert!(script.contains("$_.Name -eq 'Default' -or $_.Name -like 'Profile*'"));
            assert!(!script.contains("Login Data"), "credentials must never be touched");
        }
    }

    #[test]
    fn raw_dry_run_item_deserializes_flags() {
        let json = r#"{
            "id": "temp",
            "paths": ["C:\\Users\\X\\AppData\\Local\\Temp"],
            "file_count": 12,
            "folder_count": 3,
            "total_size": 4096,
            "locked_count": 2,
            "missing": false,
            "inaccessible": true,
            "sample_paths": ["C:\\a.tmp"],
            "locked_sample": ["C:\\b.tmp"]
        }"#;
        let raw: RawDryRunItem = serde_json::from_str(json).expect("dry run item");
        assert_eq!(raw.id, "temp");
        assert_eq!(raw.file_count, 12);
        assert_eq!(raw.folder_count, 3);
        assert_eq!(raw.total_size, 4096);
        assert_eq!(raw.locked_count, 2);
        assert!(!raw.missing);
        assert!(raw.inaccessible);
        assert_eq!(raw.sample_paths.len(), 1);
        assert_eq!(raw.locked_sample.len(), 1);
    }

    #[test]
    fn raw_dry_run_item_defaults_folder_count_when_absent() {
        let raw: RawDryRunItem =
            serde_json::from_str(r#"{ "id": "temp", "file_count": 1 }"#).expect("dry run item");
        assert_eq!(raw.folder_count, 0);
        assert!(raw.paths.is_empty());
        assert_eq!(raw.total_size, 0);
    }

    #[test]
    fn measure_script_is_non_destructive() {
        let script = measure_script();
        assert!(script.contains("Get-ChildItem"), "measure must enumerate");
        assert!(!script.contains("Remove-Item"), "measure must not delete");
        assert!(!script.contains("Move-Item"), "measure must not move");
        assert!(
            !script.contains("Clear-RecycleBin"),
            "measure must not empty the recycle bin"
        );
        assert!(
            !script.contains("Stop-Service"),
            "measure must not touch services"
        );
    }

    #[test]
    fn measure_script_reports_inaccessible_system_targets() {
        let script = measure_script();
        for field in ["temp", "windows_temp", "prefetch", "delivery", "update"] {
            assert!(
                script.contains(&format!("Mark-WinCoreInaccessible '{field}'")),
                "measure must classify accessibility for {field}"
            );
        }
        assert!(
            script.contains("inaccessible = @($script:inaccessible)"),
            "measure must emit the inaccessible field list"
        );
    }

    #[test]
    fn measure_and_dry_run_share_system_targets() {
        let measure = measure_script();
        let dry = dry_run_script(
            &ALL_OPTIONS
                .iter()
                .map(|id| id.to_string())
                .collect::<Vec<_>>(),
        );
        for target in [
            r"Join-Path $env:SystemRoot 'Temp'",
            r"Join-Path $env:SystemRoot 'Prefetch'",
            r"Join-Path $env:SystemRoot 'ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache'",
            r"Join-Path $env:SystemRoot 'SoftwareDistribution\Download'",
        ] {
            assert!(
                measure.contains(target),
                "measure script must reference {target}"
            );
            assert!(
                dry.contains(target),
                "dry-run script must reference {target}"
            );
        }
    }

    #[test]
    fn size_snapshot_defaults_inaccessible_when_missing() {
        let snapshot: SizeSnapshot =
            serde_json::from_str(r#"{ "temp": 10, "browser": 0 }"#).expect("size snapshot");
        assert_eq!(snapshot.temp, 10);
        assert_eq!(snapshot.browser, 0);
        assert!(
            snapshot.inaccessible.is_empty(),
            "missing inaccessible key must default to empty"
        );

        let with_inaccessible: SizeSnapshot =
            serde_json::from_str(r#"{ "temp": 0, "inaccessible": ["windows_temp", "update"] }"#)
                .expect("size snapshot with inaccessible");
        assert_eq!(
            with_inaccessible.inaccessible,
            vec!["windows_temp", "update"]
        );
    }

    /// Read-only probe against the real filesystem. Never deletes, moves or
    /// changes anything; only enumerates sizes and accessibility so the
    /// results can be reviewed in test output (`--nocapture`).
    #[test]
    fn target_validation_probe_read_only() {
        let ids = ALL_OPTIONS
            .iter()
            .map(|id| id.to_string())
            .collect::<Vec<_>>();

        let sizes = measure();
        println!(
            "measure: temp={} windows_temp={} prefetch={} delivery={} update={} browser={} thumbnail={} recycle={} inaccessible={:?}",
            sizes.temp,
            sizes.windows_temp,
            sizes.prefetch,
            sizes.delivery,
            sizes.update,
            sizes.browser,
            sizes.thumbnail,
            sizes.recycle,
            sizes.inaccessible
        );

        match dry_run(&ids) {
            Ok(dry) => {
                println!(
                    "dry_run: admin={} total_files={} total_size={} items={}",
                    dry.is_admin,
                    dry.total_files,
                    dry.total_size,
                    dry.items.len()
                );
                assert_eq!(
                    dry.items.len(),
                    ALL_OPTIONS.len(),
                    "dry-run must cover all 10 cleanup options"
                );
                for item in &dry.items {
                    println!(
                        "  {:<20} files={:<6} folders={:<6} size={:<10} locked={:<5} missing={} inaccessible={}",
                        item.id,
                        item.file_count,
                        item.folder_count,
                        item.total_size,
                        item.locked_count,
                        item.missing,
                        item.inaccessible
                    );
                }
            }
            Err(error) => {
                eprintln!(
                    "dry_run probe error (non-destructive, reported without failing): {} ({})",
                    error.message, error.code
                );
            }
        }
    }

    #[test]
    fn quarantine_move_then_restore_preserves_content_and_paths() {
        let base =
            std::env::temp_dir().join(format!("wincorex-quarantine-{}", uuid::Uuid::new_v4()));
        let source_root = base.join("src");
        let backup_root = base.join("backups").join("hist-1-cleanup");
        std::fs::create_dir_all(&source_root).expect("create source root");
        std::fs::create_dir_all(&backup_root).expect("create backup root");

        let nested = source_root.join("a").join("b");
        std::fs::create_dir_all(&nested).expect("create nested dir");

        let mut originals: Vec<(std::path::PathBuf, Vec<u8>)> = Vec::new();
        for (name, content) in [
            ("top.txt", b"top-content".to_vec()),
            ("nested.bin", vec![0u8, 1, 2, 3, 255]),
        ] {
            let path = if name == "top.txt" {
                source_root.join(name)
            } else {
                nested.join(name)
            };
            std::fs::write(&path, &content).expect("write source file");
            originals.push((path, content));
        }

        // Forward move into quarantine (mirrors PowerShell mapping).
        for (path, _) in &originals {
            quarantine_move(path, &backup_root).expect("quarantine move");
        }
        for (path, _) in &originals {
            assert!(!path.exists(), "source file must have been moved out");
        }

        let (restored, skipped) = restore_quarantine(&backup_root).expect("restore");
        assert_eq!(restored, 2);
        assert_eq!(skipped, 0);

        for (path, content) in &originals {
            let actual = std::fs::read(path).expect("restored file readable");
            assert_eq!(&actual, content, "content of {} must match", path.display());
        }
        assert!(
            !dir_has_files(&backup_root),
            "quarantine must be emptied after a full restore"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn restore_never_overwrites_existing_files() {
        let base = std::env::temp_dir().join(format!("wincorex-conflict-{}", uuid::Uuid::new_v4()));
        let backup_root = base.join("backups").join("hist-1-cleanup");
        std::fs::create_dir_all(&backup_root).expect("create backup root");

        let original = base.join("file.txt");
        let quarantined_content = b"quarantined-version".to_vec();
        let newer_content = b"newer-version".to_vec();

        std::fs::write(&original, &quarantined_content).expect("write source");
        quarantine_move(&original, &backup_root).expect("quarantine move");
        assert!(!original.exists(), "source moved out");

        // A newer file appears at the original path.
        std::fs::write(&original, &newer_content).expect("write newer");

        let (restored, skipped) = restore_quarantine(&backup_root).expect("restore");
        assert_eq!(restored, 0);
        assert_eq!(skipped, 1);

        assert_eq!(
            std::fs::read(&original).expect("read"),
            newer_content,
            "existing file must never be overwritten"
        );
        assert!(
            dir_has_files(&backup_root),
            "conflicting backup must remain in quarantine"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn restore_handles_partial_failure_without_data_loss() {
        let base = std::env::temp_dir().join(format!("wincorex-partial-{}", uuid::Uuid::new_v4()));
        let backup_root = base.join("backups").join("hist-1-cleanup");
        std::fs::create_dir_all(&backup_root).expect("create backup root");

        // 1) Valid file that restores cleanly.
        let good = base.join("good.txt");
        let good_content = b"good".to_vec();
        std::fs::write(&good, &good_content).expect("write good");
        quarantine_move(&good, &backup_root).expect("quarantine good");

        // 2) Conflicting file whose original path now exists.
        let conflict = base.join("conflict.txt");
        std::fs::write(&conflict, b"old".to_vec()).expect("write conflict source");
        quarantine_move(&conflict, &backup_root).expect("quarantine conflict");
        std::fs::write(&conflict, b"new".to_vec()).expect("write conflicting newer");

        // 3) Malformed entry without a drive component (direct child of root).
        let orphan = backup_root.join("orphan.txt");
        std::fs::write(&orphan, b"orphan".to_vec()).expect("write orphan");

        let (restored, skipped) = restore_quarantine(&backup_root).expect("restore");
        assert_eq!(restored, 1, "only the valid file restores");
        assert_eq!(skipped, 2, "conflict + malformed are skipped");

        // No data loss anywhere.
        assert_eq!(std::fs::read(&good).expect("read good"), good_content);
        assert_eq!(
            std::fs::read(&conflict).expect("read conflict"),
            b"new".to_vec()
        );
        assert!(orphan.exists(), "orphan file must remain in quarantine");
        assert!(
            dir_has_files(&backup_root),
            "unrestored files must remain in quarantine"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn restore_files_rejects_missing_backup_root() {
        let base =
            std::env::temp_dir().join(format!("wincorex-missingroot-{}", uuid::Uuid::new_v4()));
        let backups = base.join("backups");
        std::fs::create_dir_all(&backups).expect("create backups dir");
        let missing = backups.join("does-not-exist-cleanup");
        let error = restore_files(&missing.to_string_lossy(), &backups)
            .expect_err("missing backup root must be rejected");
        assert_eq!(error.code, "invalid_backup");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn quarantine_relative_path_matches_powershell_mapping() {
        // PowerShell: $rel = $item.FullName -replace ':', '' -replace '[\\/]+', '\'
        assert_eq!(
            quarantine_relative_path(r"C:\Users\A\B\c.txt"),
            r"C\Users\A\B\c.txt"
        );
        assert_eq!(
            quarantine_relative_path(r"D:/Data/x/y.bin"),
            r"D\Data\x\y.bin"
        );
        assert_eq!(
            quarantine_relative_path(r"C:\Windows\Temp\a b.tmp"),
            r"C\Windows\Temp\a b.tmp"
        );

        for input in [r"C:\Users\A\B\c.txt", r"D:/Data/x/y.bin", r"E:\single.txt"] {
            let rel = quarantine_relative_path(input);
            let back = original_from_relative(&rel).expect("round trip");
            assert_eq!(back.replace('/', "\\"), input.replace('/', "\\"));
        }
    }

    #[test]
    fn restored_path_matches_recorded_original() {
        // Restore reconstructs the original path purely from the directory
        // structure, independent of any recorded `backup` string. Verify the
        // reconstruction equals the recorded original absolute path.
        let base = std::env::temp_dir().join(format!("wincorex-record-{}", uuid::Uuid::new_v4()));
        let backup_root = base.join("backups").join("hist-1-cleanup");
        std::fs::create_dir_all(&backup_root).expect("create backup root");

        let source = base.join("deep").join("file with space.txt");
        std::fs::create_dir_all(source.parent().unwrap()).expect("create parent");
        std::fs::write(&source, b"data").expect("write source");

        let dest = quarantine_move(&source, &backup_root).expect("quarantine move");
        let rel = dest.strip_prefix(&backup_root).expect("strip prefix");
        let reconstructed = original_from_relative(&rel.to_string_lossy()).expect("reconstruct");

        assert_eq!(
            reconstructed.replace('/', "\\"),
            source.to_string_lossy().replace('/', "\\"),
            "reconstructed path must match the recorded original"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn requires_admin_flags_only_admin_operations() {
        let admin_ids = [
            "windows_update_cache",
            "delivery_optimization",
            "windows_temp",
            "prefetch",
        ];
        let non_admin_ids = [
            "temp",
            "browser",
            "thumbnail",
            "dns_cache",
            "recycle_bin",
            "game_cache",
        ];

        for id in admin_ids {
            assert!(requires_admin(id), "{id} must require elevation");
        }
        for id in non_admin_ids {
            assert!(!requires_admin(id), "{id} must not require elevation");
        }
        assert!(
            !requires_admin("nonsense"),
            "unknown ids must not require elevation"
        );
    }

    #[test]
    fn options_requires_admin_matches_requires_admin() {
        let items = options();
        assert_eq!(items.len(), ALL_OPTIONS.len());
        for item in &items {
            assert_eq!(
                item.requires_admin,
                requires_admin(&item.id),
                "option metadata must match the shared admin gate for {}",
                item.id
            );
        }
        // Every id from ALL_OPTIONS is present.
        for id in ALL_OPTIONS {
            assert!(
                items.iter().any(|item| item.id == id),
                "missing option {id}"
            );
        }
    }

    #[test]
    fn services_to_restart_mirrors_prior_state() {
        assert_eq!(services_to_restart(true, true), vec!["wuauserv", "bits"]);
        assert_eq!(services_to_restart(true, false), vec!["wuauserv"]);
        assert_eq!(services_to_restart(false, true), vec!["bits"]);
        assert!(
            services_to_restart(false, false).is_empty(),
            "a stopped service must never be restarted"
        );
    }

    #[test]
    fn cleanup_script_captures_and_restores_service_state() {
        let script = cleanup_script(&["windows_update_cache".to_string()], None);

        // Captures the prior running state of both services.
        assert!(
            script.contains("$wuauWasRunning"),
            "must capture wuauserv state"
        );
        assert!(
            script.contains("$bitsWasRunning"),
            "must capture bits state"
        );
        assert!(
            script.contains("Get-Service -Name wuauserv"),
            "must query wuauserv prior state"
        );
        assert!(
            script.contains("Get-Service -Name bits"),
            "must query bits prior state"
        );

        // Stop + clear are wrapped in try/finally so services are restarted
        // even when the clear step throws.
        assert!(script.contains("finally"), "must use try/finally");
        assert!(
            script.contains("if ($wuauWasRunning) { try { Start-Service -Name wuauserv"),
            "wuauserv restart must be conditional on prior state"
        );
        assert!(
            script.contains("if ($bitsWasRunning) { try { Start-Service -Name bits"),
            "bits restart must be conditional on prior state"
        );

        // The old unconditional stop (SilentlyContinue) is gone; stopping is
        // now guarded by the prior-state flag and uses -ErrorAction Stop.
        assert!(
            !script.contains("Stop-Service -Name wuauserv -Force -ErrorAction SilentlyContinue"),
            "old unconditional wuauserv stop must be gone"
        );
        assert!(
            !script.contains("Stop-Service -Name bits -Force -ErrorAction SilentlyContinue"),
            "old unconditional bits stop must be gone"
        );
    }

    #[test]
    fn cleanup_accounting_never_counts_failures_as_success() {
        // (size, succeeded): two successful removals, two failures.
        let items = [
            (100u64, true),
            (200u64, false), // locked/inaccessible -> skipped
            (50u64, true),
            (0u64, false), // skipped; its size must not matter
        ];
        let (freed, removed, skipped) = cleanup_accounting(&items);
        assert_eq!(freed, 150, "failed items never contribute bytes");
        assert_eq!(removed, 2, "only successful items are removed");
        assert_eq!(skipped, 2, "failed items are reported as skipped");
    }

    #[test]
    fn cleanup_accounting_empty_yields_zero_success() {
        let (freed, removed, skipped) = cleanup_accounting(&[]);
        assert_eq!((freed, removed, skipped), (0, 0, 0));

        // A successful removal of a zero-byte file still counts as removed,
        // even though it contributes no freed bytes.
        assert_eq!(cleanup_accounting(&[(0u64, true)]), (0, 1, 0));
    }

    #[test]
    fn cleanup_accounting_saturates_instead_of_overflowing() {
        let items = [(u64::MAX, true), (u64::MAX, true), (10u64, false)];
        let (freed, removed, skipped) = cleanup_accounting(&items);
        assert_eq!(freed, u64::MAX, "byte accounting must saturate");
        assert_eq!(removed, 2);
        assert_eq!(skipped, 1);
    }
}

use crate::error::{ApiError, ApiResult};
use crate::powershell::run_script;
use crate::system::extract_json;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Instant;

#[derive(Debug, Clone, Serialize)]
pub struct CleanupOption {
    pub id: String,
    pub label: String,
    pub description: String,
    pub risk: String,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupResult {
    pub freed_bytes: u64,
    pub removed_files: u64,
    pub skipped_files: u64,
    pub duration_ms: u64,
    pub summary: String,
}

pub const ALL_OPTIONS: [&str; 9] = [
    "temp",
    "windows_temp",
    "prefetch",
    "browser",
    "thumbnail",
    "dns_cache",
    "delivery_optimization",
    "windows_update_cache",
    "recycle_bin",
];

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
    ];
    rows.iter()
        .map(|(id, label, description, risk)| CleanupOption {
            id: id.to_string(),
            label: label.to_string(),
            description: description.to_string(),
            risk: risk.to_string(),
            selected: defaults.contains(id),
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

fn ps_array(ids: &[String]) -> String {
    ids.iter()
        .map(|id| format!("'{}'", id.replace('\'', "''")))
        .collect::<Vec<_>>()
        .join(",")
}

fn cleanup_script(ids: &[String]) -> String {
    format!(
        r#"
$script:freed = [int64]0
$script:removed = 0
$script:skipped = 0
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
      Remove-Item -LiteralPath $item.FullName -Force -ErrorAction Stop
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
    foreach ($relative in @('Cache', 'Code Cache', 'GPUCache', 'DawnGraphiteCache', 'DawnWebGPUCache', 'Service Worker\CacheStorage')) {{
      Clear-WinCoreFolder (Join-Path $profile.FullName $relative)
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
  try {{ Stop-Service -Name wuauserv -Force -ErrorAction SilentlyContinue }} catch {{}}
  try {{ Stop-Service -Name bits -Force -ErrorAction SilentlyContinue }} catch {{}}
  Start-Sleep -Milliseconds 400
  Clear-WinCoreFolder (Join-Path $env:SystemRoot 'SoftwareDistribution\Download')
  try {{ Start-Service -Name wuauserv -ErrorAction SilentlyContinue }} catch {{}}
  try {{ Start-Service -Name bits -ErrorAction SilentlyContinue }} catch {{}}
}}
if ($options -contains 'recycle_bin') {{
  try {{
    $shell = New-Object -ComObject Shell.Application
    $recycle = $shell.NameSpace(10)
    foreach ($item in @($recycle.Items())) {{
      try {{
        $script:freed += [int64]$item.Size
        $script:removed += 1
      }} catch {{}}
    }}
  }} catch {{}}
  try {{ Clear-RecycleBin -Force -ErrorAction Stop }} catch {{ $script:skipped += 1 }}
}}
[pscustomobject]@{{
  freed_bytes = [int64]$script:freed
  removed_files = [int64]$script:removed
  skipped_files = [int64]$script:skipped
}} | ConvertTo-Json -Compress
"#,
        options = ps_array(ids)
    )
}

pub fn perform(ids: &[String], language: &str) -> ApiResult<CleanupResult> {
    let ids = validated_ids(ids)?;
    let admin_required = ids
        .iter()
        .any(|id| id == "windows_update_cache" || id == "delivery_optimization");
    let started = Instant::now();
    let script = cleanup_script(&ids);
    let output = run_script(&script, admin_required, 900)?;
    let json = extract_json(&output)?;
    let value: Value = serde_json::from_str(&json).map_err(|error| {
        ApiError::new("parse_error", "Temizlik sonucu okunamadı.").with_detail(error.to_string())
    })?;
    let freed_bytes = value
        .get("freed_bytes")
        .and_then(|item| item.as_u64())
        .unwrap_or(0);
    let removed_files = value
        .get("removed_files")
        .and_then(|item| item.as_u64())
        .unwrap_or(0);
    let skipped_files = value
        .get("skipped_files")
        .and_then(|item| item.as_u64())
        .unwrap_or(0);
    let duration_ms = started.elapsed().as_millis() as u64;
    let summary = if language == "en" {
        format!("{removed_files} files removed, {skipped_files} skipped.")
    } else {
        format!("{removed_files} dosya silindi, {skipped_files} dosya atlandı.")
    };
    Ok(CleanupResult {
        freed_bytes,
        removed_files,
        skipped_files,
        duration_ms,
        summary,
    })
}

#[derive(Debug, Default, Deserialize)]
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
}

pub fn measure() -> SizeSnapshot {
    let script = r#"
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
    foreach ($relative in @('Cache', 'Code Cache', 'GPUCache', 'DawnGraphiteCache', 'DawnWebGPUCache', 'Service Worker\CacheStorage')) {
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
[pscustomobject]@{
  temp = (Get-WinCoreBytes $env:TEMP)
  browser = [int64]$browser
  thumbnail = (Get-WinCoreBytes (Join-Path $env:LOCALAPPDATA 'Microsoft\Windows\Explorer') 'thumbcache_*.db')
  prefetch = (Get-WinCoreBytes (Join-Path $env:SystemRoot 'Prefetch') '*.pf')
  windows_temp = (Get-WinCoreBytes (Join-Path $env:SystemRoot 'Temp'))
  delivery = (Get-WinCoreBytes (Join-Path $env:SystemRoot 'ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache'))
  update = (Get-WinCoreBytes (Join-Path $env:SystemRoot 'SoftwareDistribution\Download'))
  recycle = [int64]$recycle
} | ConvertTo-Json -Compress
"#;
    match run_script(script, false, 180) {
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

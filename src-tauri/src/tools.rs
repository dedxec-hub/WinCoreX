use crate::error::{ApiError, ApiResult};
use crate::powershell::run_script;
use crate::types::ToolResult;
use std::time::Instant;

/// Whitelist of allowed system tool identifiers.
/// Only these values can be passed from the frontend via run_system_tool.
/// Any other value will be rejected to prevent command injection.
fn is_allowed_tool_id(id: &str) -> bool {
    matches!(id, "activation" | "sfc" | "dism" | "update")
}

pub fn run(id: &str) -> ApiResult<ToolResult> {
    // Validate id against whitelist before any processing
    if !is_allowed_tool_id(id) {
        return Err(ApiError::validation(
            "Yetkisiz sistem aracı erişimi denendi.",
        ));
    }

    match id {
        "activation" => activation(),
        "sfc" => sfc(),
        "dism" => dism(),
        "update" => update_status(),
        _ => Err(ApiError::validation("Bilinmeyen sistem aracı.")), // Should not reach here due to whitelist check above
    }
}

fn activation() -> ApiResult<ToolResult> {
    let script = r#"
$appId = '55c92734-d682-4d71-983e-d6ec3f16059f'
$items = @(Get-CimInstance SoftwareLicensingProduct -Filter "PartialProductKey IS NOT NULL AND ApplicationId='$appId'" -ErrorAction Stop)
$windows = @($items | Where-Object { $_.Name -like '*Windows*' } | Select-Object -First 1)
if ($windows.Count -eq 0) { throw 'Windows lisans bilgisi bulunamadı.' }
$status = [int]$windows.LicenseStatus
$label = switch ($status) {
  0 { 'Etkinleştirilmedi' }
  1 { 'Etkinleştirildi' }
  2 { 'İlk açılış grace süresi' }
  3 { 'Ek grace süresi' }
  4 { 'Orijinal olmayan grace süresi' }
  5 { 'Bildirim modu' }
  6 { 'Genişletilmiş grace süresi' }
  default { "Bilinmeyen durum ($status)" }
}
$expiry = ''
if ($windows.GracePeriodRemaining -gt 0) {
  $expiry = "Kalan süre: $([math]::Round($windows.GracePeriodRemaining / 1440, 0)) gün"
}
@(
  "Ürün: $($windows.Name)"
  "Lisans durumu: $label"
  "Kısmi ürün anahtarı: $($windows.PartialProductKey)"
  $expiry
) | Where-Object { -not [string]::IsNullOrWhiteSpace($_) } | Out-String
"#;
    let started = Instant::now();
    let output = run_script(script, false, 120)?;
    Ok(ToolResult::ok(
        "tools.activationTitle",
        output,
        started.elapsed().as_millis() as u64,
    ))
}

fn sfc() -> ApiResult<ToolResult> {
    let script = r#"
$outFile = Join-Path $env:TEMP ("wincorex-sfc-" + [guid]::NewGuid().ToString('N') + '.txt')
try {
  $process = Start-Process -FilePath 'sfc.exe' -ArgumentList '/scannow' -Wait -PassThru -WindowStyle Hidden -RedirectStandardOutput $outFile
  $text = ''
  if (Test-Path -LiteralPath $outFile) {
    $text = Get-Content -LiteralPath $outFile -Raw -Encoding Unicode -ErrorAction SilentlyContinue
    if ([string]::IsNullOrWhiteSpace($text)) {
      $text = Get-Content -LiteralPath $outFile -Raw -Encoding UTF8 -ErrorAction SilentlyContinue
    }
  }
  if ([string]::IsNullOrWhiteSpace($text)) { $text = 'SFC tamamlandı; konsol çıktısı alınamadı.' }
  "ExitCode: $($process.ExitCode)`n$text"
} finally {
  if (Test-Path -LiteralPath $outFile) { Remove-Item -LiteralPath $outFile -Force -ErrorAction SilentlyContinue }
}
"#;
    let started = Instant::now();
    let output = run_script(script, true, 5_400)?;
    Ok(ToolResult::ok(
        "tools.sfc",
        output,
        started.elapsed().as_millis() as u64,
    ))
}

fn dism() -> ApiResult<ToolResult> {
    let script = r#"
$out = (& DISM.exe /Online /Cleanup-Image /RestoreHealth 2>&1 | Out-String)
"ExitCode: $LASTEXITCODE`n$out"
"#;
    let started = Instant::now();
    let output = run_script(script, true, 5_400)?;
    Ok(ToolResult::ok(
        "tools.dism",
        output,
        started.elapsed().as_millis() as u64,
    ))
}

fn update_status() -> ApiResult<ToolResult> {
    let script = r#"
$service = Get-Service -Name wuauserv -ErrorAction SilentlyContinue
$lines = @()
if ($service) {
  $lines += "Windows Update hizmeti: $($service.Status) / $($service.StartType)"
} else {
  $lines += 'Windows Update hizmeti bulunamadı.'
}
$recent = @(Get-HotFix -ErrorAction SilentlyContinue | Where-Object { $_.InstalledOn } | Sort-Object InstalledOn -Descending | Select-Object -First 5)
if ($recent.Count -gt 0) {
  $lines += ''
  $lines += 'Son yüklenen güncellemeler:'
  foreach ($item in $recent) {
    $installed = ''
    if ($item.InstalledOn) { $installed = ([datetime]$item.InstalledOn).ToString('yyyy-MM-dd') }
    $lines += " - $($item.HotFixID)  $installed  $($item.Description)"
  }
} else {
  $lines += 'Yüklü güncelleme kaydı bulunamadı.'
}
$pending = @(Get-CimInstance -Namespace root\cimv2 -ClassName Win32_QuickFixEngineering -ErrorAction SilentlyContinue)
$lines -join "`n"
"#;
    let started = Instant::now();
    let output = run_script(script, false, 180)?;
    Ok(ToolResult::ok(
        "tools.updatesTitle",
        output,
        started.elapsed().as_millis() as u64,
    ))
}

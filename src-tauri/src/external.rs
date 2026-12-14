use crate::error::{ApiError, ApiResult};
use crate::powershell::{open_path, quote_ps, run_script};
use crate::types::ToolResult;
use std::path::{Path, PathBuf};
use std::time::Instant;

pub const WINUTIL_URL: &str =
    "https://github.com/ChrisTitusTech/winutil/releases/latest/download/winutil.ps1";
const REVO_PACKAGE: &str = "RevoUninstaller.RevoUninstaller";

fn find_revo() -> Option<PathBuf> {
    let roots = [
        std::env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".to_string()),
        std::env::var("ProgramFiles(x86)")
            .unwrap_or_else(|_| "C:\\Program Files (x86)".to_string()),
    ];
    let relative = [
        "VS Revo Group\\Revo Uninstaller\\RevoUninstaller.exe",
        "VS Revo Group\\Revo Uninstaller Pro\\RevoUninstaller.exe",
        "Revo Uninstaller\\RevoUninstaller.exe",
    ];
    for root in roots {
        let base = Path::new(&root);
        for suffix in relative {
            let candidate = base.join(suffix);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn locate_revo() -> ApiResult<Option<PathBuf>> {
    let script = r#"
$roots = @($env:ProgramFiles, ${env:ProgramFiles(x86)})
$found = ''
foreach ($root in $roots) {
  if ([string]::IsNullOrWhiteSpace($root)) { continue }
  $group = Join-Path $root 'VS Revo Group'
  if (-not (Test-Path -LiteralPath $group)) { continue }
  $item = Get-ChildItem -LiteralPath $group -Filter 'RevoUninstaller.exe' -Recurse -File -ErrorAction SilentlyContinue | Select-Object -First 1
  if ($item) { $found = $item.FullName; break }
}
$found
"#;
    let output = run_script(script, false, 60).unwrap_or_default();
    let line = output
        .lines()
        .map(str::trim)
        .filter(|line| line.to_lowercase().ends_with(".exe"))
        .last()
        .unwrap_or("");
    if line.is_empty() {
        Ok(None)
    } else {
        Ok(Some(PathBuf::from(line)))
    }
}

pub fn launch(id: &str, data_dir: &Path) -> ApiResult<ToolResult> {
    match id {
        "revo" => launch_revo(),
        "winutil" => launch_winutil(data_dir),
        _ => Err(ApiError::validation("Bilinmeyen harici araç.")),
    }
}

fn launch_revo() -> ApiResult<ToolResult> {
    if let Some(path) = find_revo().or_else(|| locate_revo().ok().flatten()) {
        open_path(&path, None, false)?;
        return Ok(ToolResult::ok(
            "op.external_tool",
            format!("Revo Uninstaller başlatıldı: {}", path.display()),
            0,
        ));
    }

    let started = Instant::now();
    let script = format!(
        r#"
$command = Get-Command winget.exe -ErrorAction SilentlyContinue
if ($null -eq $command) {{ throw 'Winget bulunamadı.' }}
$out = (& winget.exe install --id {package} --exact --silent --accept-package-agreements --accept-source-agreements --disable-interactivity --output-locale en-US 2>&1 | Out-String)
$code = $LASTEXITCODE
if ($code -ne 0) {{ throw "Winget kurulumu başarısız oldu (exit $code).`n$out" }}
$out
"#,
        package = quote_ps(REVO_PACKAGE)
    );
    let output = run_script(&script, true, 1_800)?;
    let installed = find_revo().or_else(|| locate_revo().ok().flatten());
    let Some(path) = installed else {
        return Err(ApiError::new(
            "launch_failed",
            "Revo Uninstaller kuruldu ancak uygulama dosyası bulunamadı.",
        )
        .with_detail(output));
    };
    open_path(&path, None, false)?;
    Ok(ToolResult::ok(
        "op.external_tool",
        format!(
            "Revo Uninstaller resmi winget paketinden kuruldu ve başlatıldı.\n{}\n{}",
            path.display(),
            output.trim()
        ),
        started.elapsed().as_millis() as u64,
    ))
}

fn launch_winutil(data_dir: &Path) -> ApiResult<ToolResult> {
    let tools_dir = data_dir.join("tools");
    std::fs::create_dir_all(&tools_dir).map_err(|error| ApiError::io(error.to_string()))?;
    let script_path = tools_dir.join("winutil.ps1");
    let path_text = script_path.to_string_lossy().to_string();

    let started = Instant::now();
    let script = format!(
        r#"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$target = {target}
$uri = {uri}
Invoke-WebRequest -Uri $uri -OutFile $target -UseBasicParsing -TimeoutSec 120
$item = Get-Item -LiteralPath $target -ErrorAction Stop
if ($item.Length -lt 50000) {{ throw 'İndirilen WinUtil betiği doğrulanamadı (dosya çok küçük).' }}
[pscustomobject]@{{ path = $target; size = $item.Length }} | ConvertTo-Json -Compress
"#,
        target = quote_ps(&path_text),
        uri = quote_ps(WINUTIL_URL)
    );
    let output = run_script(&script, false, 300)?;
    if !script_path.is_file() {
        return Err(
            ApiError::new("download_failed", "WinUtil resmi kaynaktan indirilemedi.")
                .with_detail(output),
        );
    }
    let size = std::fs::metadata(&script_path)
        .map(|meta| meta.len())
        .unwrap_or(0);
    if size < 50_000 {
        return Err(ApiError::new(
            "download_failed",
            "WinUtil indirmesi doğrulanamadı.",
        ));
    }
    let parameters = format!(
        "-NoLogo -NoProfile -ExecutionPolicy Bypass -File \"{}\"",
        path_text
    );
    open_path(Path::new("powershell.exe"), Some(&parameters), false)?;
    Ok(ToolResult::ok(
        "op.external_tool",
        format!(
            "WinUtil resmi GitHub sürümünden indirildi ({} bayt) ve başlatıldı.\n{}",
            size, path_text
        ),
        started.elapsed().as_millis() as u64,
    ))
}

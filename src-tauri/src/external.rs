use crate::error::{ApiError, ApiResult};
use crate::powershell::{open_path, quote_ps, run_script};
use crate::types::ToolResult;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// WinUtil is pinned to a specific upstream release instead of the mutable
/// `latest` URL. The digest below was computed from the official release asset
/// and is checked before anything is executed. When bumping WINUTIL_VERSION,
/// download the matching asset and update WINUTIL_SHA256 as well; a mismatch
/// fails closed and the script is never launched.
const WINUTIL_VERSION: &str = "26.11.13";
const WINUTIL_URL: &str =
    "https://github.com/ChrisTitusTech/winutil/releases/download/26.11.13/winutil.ps1";
const WINUTIL_SHA256: &str = "e9d05a59d564b4fbb61fcfa1a594504a0f81e8d27c787119e72a99b57ddbe66d";
const WINUTIL_MIN_BYTES: u64 = 50_000;
const WINUTIL_MAX_BYTES: u64 = 8 * 1024 * 1024;
const REVO_PACKAGE: &str = "RevoUninstaller.RevoUninstaller";

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Refuse to download or execute anything unless the pinned URL and digest are
/// present. This is a deliberate fail-closed check: removing the constants can
/// never silently re-enable unverified execution.
fn ensure_winutil_verification_configured() -> ApiResult<()> {
    let pinned_url = WINUTIL_URL
        .starts_with("https://github.com/ChrisTitusTech/winutil/releases/download/")
        && WINUTIL_URL.contains(WINUTIL_VERSION)
        && !WINUTIL_URL.contains("/latest/");
    if !pinned_url || !is_sha256_hex(WINUTIL_SHA256) {
        return Err(ApiError::new(
            "verification_unavailable",
            "WinUtil güvenlik doğrulaması yapılandırılmadığı için başlatılmadı. Sabitlenmiş sürüm ve SHA-256 değeri olmadan uzak betik çalıştırılmaz.",
        ));
    }
    Ok(())
}

fn sha256_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;

    let mut output = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        let _ = write!(output, "{byte:02x}");
    }
    output
}

/// Returns the verified digest or a human-readable reason for the failure.
fn verify_winutil_file(path: &Path) -> Result<String, String> {
    let metadata = std::fs::metadata(path).map_err(|error| error.to_string())?;
    if metadata.len() < WINUTIL_MIN_BYTES {
        return Err(format!("dosya çok küçük ({} bayt)", metadata.len()));
    }
    if metadata.len() > WINUTIL_MAX_BYTES {
        return Err(format!("dosya beklenenden büyük ({} bayt)", metadata.len()));
    }
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let actual = sha256_hex(&bytes);
    if !actual.eq_ignore_ascii_case(WINUTIL_SHA256) {
        return Err(format!(
            "SHA-256 uyuşmuyor (beklenen {WINUTIL_SHA256}, alınan {actual})"
        ));
    }
    Ok(actual)
}

/// Keeps a single verified WinUtil version on disk. Older versioned copies and
/// leftover `.download` files are removed; the file that is about to be
/// launched is always preserved.
fn prune_old_winutil_files(tools_dir: &Path, keep_script: &Path, keep_download: &Path) {
    let Ok(entries) = std::fs::read_dir(tools_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path == keep_script || path == keep_download {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("winutil-")
            && (name.ends_with(".ps1") || name.ends_with(".ps1.download"))
        {
            let _ = std::fs::remove_file(&path);
        }
    }
}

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
    ensure_winutil_verification_configured()?;

    let tools_dir = data_dir.join("tools");
    std::fs::create_dir_all(&tools_dir).map_err(|error| ApiError::io(error.to_string()))?;
    let script_path = tools_dir.join(format!("winutil-{WINUTIL_VERSION}.ps1"));
    let download_path = tools_dir.join(format!("winutil-{WINUTIL_VERSION}.ps1.download"));
    let path_text = script_path.to_string_lossy().to_string();

    let started = Instant::now();

    // Reuse a previously verified copy without hitting the network, but verify
    // it again on every launch so local tampering is detected too.
    let mut verified = verify_winutil_file(&script_path);
    if verified.is_err() {
        let download_text = download_path.to_string_lossy().to_string();
        let script = format!(
            r#"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$target = {target}
$uri = {uri}
if (Test-Path -LiteralPath $target) {{ Remove-Item -LiteralPath $target -Force }}
Invoke-WebRequest -Uri $uri -OutFile $target -UseBasicParsing -TimeoutSec 120
$item = Get-Item -LiteralPath $target -ErrorAction Stop
[pscustomobject]@{{ path = $target; size = $item.Length }} | ConvertTo-Json -Compress
"#,
            target = quote_ps(&download_text),
            uri = quote_ps(WINUTIL_URL)
        );
        let output = run_script(&script, false, 300).inspect_err(|_| {
            let _ = std::fs::remove_file(&download_path);
        })?;
        if !download_path.is_file() {
            return Err(ApiError::new(
                "download_failed",
                format!("WinUtil {WINUTIL_VERSION} resmi kaynaktan indirilemedi."),
            )
            .with_detail(output));
        }
        match verify_winutil_file(&download_path) {
            Ok(hash) => {
                if script_path.exists() {
                    let _ = std::fs::remove_file(&script_path);
                }
                std::fs::rename(&download_path, &script_path).map_err(|error| {
                    let _ = std::fs::remove_file(&download_path);
                    ApiError::io(format!("Doğrulanan WinUtil dosyası taşınamadı: {error}"))
                })?;
                verified = Ok(hash);
            }
            Err(reason) => {
                let _ = std::fs::remove_file(&download_path);
                return Err(ApiError::new(
                    "hash_mismatch",
                    "WinUtil indirildi ancak SHA-256 doğrulaması başarısız oldu. Betik güvenlik nedeniyle çalıştırılmadı.",
                )
                .with_detail(format!("{reason}; kaynak: {WINUTIL_URL}")));
            }
        }
    }

    if verified.is_ok() {
        prune_old_winutil_files(&tools_dir, &script_path, &download_path);
    }

    // Fail closed: never launch if verification did not produce a digest.
    let hash = match verified {
        Ok(hash) => hash,
        Err(reason) => {
            let _ = std::fs::remove_file(&download_path);
            return Err(ApiError::new(
                "hash_mismatch",
                "WinUtil kimliği doğrulanamadığı için çalıştırılmadı.",
            )
            .with_detail(reason));
        }
    };
    let parameters = format!(
        "-NoLogo -NoProfile -ExecutionPolicy Bypass -File \"{}\"",
        path_text
    );
    open_path(Path::new("powershell.exe"), Some(&parameters), false)?;
    Ok(ToolResult::ok(
        "op.external_tool",
        format!(
            "WinUtil {WINUTIL_VERSION} indirildi, SHA-256 doğrulandı ({}...) ve başlatıldı.\n{}",
            &hash[..12],
            path_text
        ),
        started.elapsed().as_millis() as u64,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn winutil_configuration_is_pinned_and_verifiable() {
        assert!(ensure_winutil_verification_configured().is_ok());
        assert!(!WINUTIL_URL.contains("/latest/"));
        assert!(WINUTIL_URL.contains(WINUTIL_VERSION));
        assert!(is_sha256_hex(WINUTIL_SHA256));
    }

    #[test]
    fn sha256_validation_rejects_untrusted_values() {
        assert!(!is_sha256_hex(""));
        assert!(!is_sha256_hex("abc"));
        assert!(!is_sha256_hex(&"z".repeat(64)));
        assert!(is_sha256_hex(&"a".repeat(64)));
    }

    #[test]
    fn old_winutil_versions_are_pruned_but_current_is_kept() {
        let dir =
            std::env::temp_dir().join(format!("wincorex-winutil-prune-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("create tools dir");
        let current = dir.join("winutil-26.11.13.ps1");
        let download = dir.join("winutil-26.11.13.ps1.download");
        let old = dir.join("winutil-25.01.01.ps1");
        let old_download = dir.join("winutil-25.01.01.ps1.download");
        let unrelated = dir.join("revo-note.txt");
        for path in [&current, &download, &old, &old_download, &unrelated] {
            std::fs::write(path, b"x").expect("write fixture");
        }

        prune_old_winutil_files(&dir, &current, &download);

        assert!(current.exists(), "current script must be kept");
        assert!(download.exists(), "current download must be kept");
        assert!(!old.exists(), "old version must be pruned");
        assert!(!old_download.exists(), "old download must be pruned");
        assert!(unrelated.exists(), "unrelated files must be kept");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn verification_rejects_file_with_wrong_hash() {
        let path = std::env::temp_dir().join(format!(
            "wincorex-winutil-verify-{}.ps1",
            std::process::id()
        ));
        let bytes = vec![0u8; WINUTIL_MIN_BYTES as usize + 1];
        std::fs::write(&path, bytes).expect("write temporary file");
        let result = verify_winutil_file(&path);
        let _ = std::fs::remove_file(&path);
        assert!(result.is_err());
    }
}

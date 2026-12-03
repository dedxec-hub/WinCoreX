use crate::error::{ApiError, ApiResult};
use crate::powershell::{open_url, quote_ps, run_script};
use crate::storage::validate_https;
use crate::system::extract_json;
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Serialize)]
pub struct UpdateCheck {
    pub configured: bool,
    pub available: bool,
    pub current_version: String,
    pub latest_version: Option<String>,
    pub notes: Option<String>,
    pub download_url: Option<String>,
    pub error: Option<String>,
}

fn parse_version(value: &str) -> Vec<u64> {
    value
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['.', '-', '+'])
        .map(|part| {
            part.chars()
                .take_while(|character| character.is_ascii_digit())
                .collect::<String>()
                .parse::<u64>()
                .unwrap_or(0)
        })
        .collect()
}

fn is_newer(latest: &str, current: &str) -> bool {
    let latest = parse_version(latest);
    let current = parse_version(current);
    let length = latest.len().max(current.len());
    for index in 0..length {
        let left = latest.get(index).copied().unwrap_or(0);
        let right = current.get(index).copied().unwrap_or(0);
        if left != right {
            return left > right;
        }
    }
    false
}

pub fn check(endpoint: &str) -> ApiResult<UpdateCheck> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let endpoint = endpoint.trim();
    if endpoint.is_empty() {
        return Ok(UpdateCheck {
            configured: false,
            available: false,
            current_version: current,
            latest_version: None,
            notes: None,
            download_url: None,
            error: None,
        });
    }
    validate_https(endpoint)?;
    let script = format!(
        r#"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$response = Invoke-RestMethod -Uri {uri} -UseBasicParsing -TimeoutSec 30 -ErrorAction Stop
$response | ConvertTo-Json -Depth 8 -Compress
"#,
        uri = quote_ps(endpoint)
    );
    let output = match run_script(&script, false, 90) {
        Ok(value) => value,
        Err(error) => {
            return Ok(UpdateCheck {
                configured: true,
                available: false,
                current_version: current,
                latest_version: None,
                notes: None,
                download_url: None,
                error: Some(format!(
                    "Güncelleme sunucusuna ulaşılamadı: {}",
                    error.message
                )),
            })
        }
    };
    let json = match extract_json(&output) {
        Ok(value) => value,
        Err(_) => {
            return Ok(UpdateCheck {
                configured: true,
                available: false,
                current_version: current,
                latest_version: None,
                notes: None,
                download_url: None,
                error: Some("Güncelleme yanıtı geçerli JSON değil.".to_string()),
            })
        }
    };
    let value: Value = match serde_json::from_str(&json) {
        Ok(value) => value,
        Err(error) => {
            return Ok(UpdateCheck {
                configured: true,
                available: false,
                current_version: current,
                latest_version: None,
                notes: None,
                download_url: None,
                error: Some(format!("Güncelleme yanıtı okunamadı: {error}")),
            })
        }
    };
    let text = |keys: &[&str]| -> Option<String> {
        for key in keys {
            if let Some(item) = value.get(*key) {
                if let Some(text) = item.as_str() {
                    if !text.trim().is_empty() {
                        return Some(text.trim().to_string());
                    }
                }
            }
        }
        None
    };
    let latest = text(&["version", "latest_version", "latestVersion", "tag_name"]);
    let Some(latest) = latest else {
        return Ok(UpdateCheck {
            configured: true,
            available: false,
            current_version: current,
            latest_version: None,
            notes: None,
            download_url: None,
            error: Some("Güncelleme yanıtında sürüm alanı bulunamadı.".to_string()),
        });
    };
    let notes = text(&["notes", "changelog", "body", "release_notes"]);
    let download_url = text(&["download_url", "downloadUrl", "url", "html_url"])
        .filter(|url| url.starts_with("https://"));
    let available = is_newer(&latest, &current);
    Ok(UpdateCheck {
        configured: true,
        available,
        current_version: current,
        latest_version: Some(latest),
        notes,
        download_url,
        error: None,
    })
}

pub fn open_url_external(url: &str) -> ApiResult<()> {
    validate_https(url)?;
    if url.is_empty() {
        return Err(ApiError::validation("Açılacak adres boş."));
    }
    open_url(url)
}

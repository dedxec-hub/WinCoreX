use crate::error::{ApiError, ApiResult};
use crate::powershell::open_url;
use crate::storage::validate_https;
use serde::Serialize;
use tauri::AppHandle;

/// Updater configuration exposed to the frontend.
///
/// The actual update check/download/install flow is handled by the official
/// Tauri updater plugin. This struct only exposes the compile-time configuration
/// so the UI can show the configured endpoint and block insecure endpoints.
#[derive(Debug, Clone, Serialize)]
pub struct UpdaterConfig {
    pub configured: bool,
    pub secure: bool,
    pub current_version: String,
    pub endpoints: Vec<String>,
}

pub fn config(app: &AppHandle) -> UpdaterConfig {
    let endpoints = app
        .config()
        .plugins
        .0
        .get("updater")
        .and_then(|value| value.get("endpoints"))
        .and_then(|value| value.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str())
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let configured = !endpoints.is_empty();
    let secure = configured && endpoints.iter().all(|url| url.starts_with("https://"));

    UpdaterConfig {
        configured,
        secure,
        current_version: app.package_info().version.to_string(),
        endpoints,
    }
}

pub fn open_url_external(url: &str) -> ApiResult<()> {
    validate_https(url)?;
    if url.is_empty() {
        return Err(ApiError::validation("Açılacak adres boş."));
    }
    open_url(url)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;
    use serde_json::Value;

    fn tauri_config() -> Value {
        let raw = include_str!("../tauri.conf.json");
        serde_json::from_str(raw).expect("valid tauri.conf.json")
    }

    fn updater_plugin_config() -> Value {
        tauri_config()
            .get("plugins")
            .and_then(|plugins| plugins.get("updater"))
            .cloned()
            .expect("updater plugin configuration")
    }

    #[test]
    fn updater_endpoints_are_https_and_pubkey_is_set() {
        let updater = updater_plugin_config();
        let endpoints = updater
            .get("endpoints")
            .and_then(|value| value.as_array())
            .expect("updater endpoints array");
        assert!(!endpoints.is_empty(), "at least one updater endpoint");

        for endpoint in endpoints {
            let url = endpoint.as_str().expect("endpoint must be a string");
            assert!(
                url.starts_with("https://"),
                "updater endpoint must use HTTPS: {url}"
            );
        }

        let pubkey = updater
            .get("pubkey")
            .and_then(|value| value.as_str())
            .expect("updater public key");
        assert!(
            !pubkey.trim().is_empty(),
            "updater public key must not be empty"
        );
    }

    #[test]
    fn updater_endpoint_points_at_the_release_repository() {
        let updater = updater_plugin_config();
        let endpoints = updater
            .get("endpoints")
            .and_then(|value| value.as_array())
            .expect("updater endpoints array");
        let urls = endpoints
            .iter()
            .filter_map(|value| value.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            urls,
            vec!["https://github.com/dedxec-hub/WinCoreX/releases/latest/download/latest.json"]
        );
    }

    #[test]
    fn updater_pubkey_is_a_minisign_public_key() {
        let updater = updater_plugin_config();
        let pubkey = updater
            .get("pubkey")
            .and_then(|value| value.as_str())
            .expect("updater public key");
        let decoded = STANDARD
            .decode(pubkey)
            .expect("updater public key must be base64");
        let text = String::from_utf8(decoded).expect("updater public key must be UTF-8");
        assert!(
            text.starts_with("untrusted comment:"),
            "minisign public keys start with an untrusted comment line"
        );
        assert!(
            text.contains("minisign public key"),
            "updater public key must be a minisign key"
        );
        assert!(
            text.lines().count() >= 2 && !text.lines().nth(1).unwrap_or("").is_empty(),
            "minisign public key payload is missing"
        );
    }

    #[test]
    fn updater_bundle_generates_signed_installer_artifacts() {
        let config = tauri_config();
        let bundle = config.get("bundle").expect("bundle configuration");
        assert_eq!(
            bundle.get("createUpdaterArtifacts"),
            Some(&Value::Bool(true)),
            "updater artifacts must be generated for signed updates"
        );
        let targets = bundle
            .get("targets")
            .and_then(|value| value.as_array())
            .expect("bundle targets");
        assert!(
            targets.iter().any(|value| value.as_str() == Some("nsis")),
            "the Windows NSIS installer is required for updater installs"
        );
        let install_mode = updater_plugin_config()
            .get("windows")
            .and_then(|value| value.get("installMode"))
            .and_then(|value| value.as_str())
            .map(str::to_string);
        assert!(
            matches!(install_mode.as_deref(), Some("passive") | Some("basicUi") | Some("quiet")),
            "unexpected updater install mode: {install_mode:?}"
        );
    }

    #[test]
    fn application_version_is_consistent_across_manifests() {
        let config = tauri_config();
        let tauri_version = config
            .get("version")
            .and_then(|value| value.as_str())
            .expect("tauri.conf.json version");
        let package: Value =
            serde_json::from_str(include_str!("../../package.json")).expect("valid package.json");
        let package_version = package
            .get("version")
            .and_then(|value| value.as_str())
            .expect("package.json version");
        let cargo = include_str!("../Cargo.toml");
        let cargo_version = cargo
            .lines()
            .find_map(|line| line.strip_prefix("version = \""))
            .and_then(|value| value.strip_suffix('"'))
            .expect("Cargo.toml package version");
        assert_eq!(tauri_version, package_version);
        assert_eq!(tauri_version, cargo_version);
    }

    #[test]
    fn latest_manifest_shape_is_valid() {
        // Mirrors the manifest emitted by tauri-action: one platform entry with
        // an HTTPS installer URL and a non-empty minisign signature.
        let manifest: Value = serde_json::from_str(
            r#"{
                "version": "1.2.3",
                "notes": "Release notes",
                "pub_date": "2026-01-01T00:00:00Z",
                "platforms": {
                    "windows-x86_64": {
                        "signature": "dW50cnVzdGVkIGNvbW1lbnQ6...",
                        "url": "https://github.com/dedxec-hub/WinCoreX/releases/download/v1.2.3/WinCoreX_1.2.3_x64-setup.nsis.zip"
                    }
                }
            }"#,
        )
        .expect("valid latest.json");
        assert_eq!(manifest["version"], "1.2.3");
        let platform = &manifest["platforms"]["windows-x86_64"];
        assert!(platform["signature"].as_str().is_some_and(|value| !value.is_empty()));
        let url = platform["url"].as_str().expect("update URL");
        assert!(url.starts_with("https://"));
        assert!(url.ends_with(".zip"));
    }

    #[test]
    fn external_url_rejects_non_https() {
        assert!(
            open_url_external("http://example.com/update").is_err(),
            "non-HTTPS URLs must be rejected before opening"
        );
    }
}

use crate::error::{ApiError, ApiResult};
use crate::personalization::{
    prepare_and_apply, read_registry_value, write_dword, write_string, Hive, RegistryWrite,
};
use crate::powershell::is_admin;
use crate::storage::{RegistryValueBackup, RollbackAction};
use crate::system;
use crate::types::ToolResult;
use serde::Serialize;
use std::time::Instant;

const EXPLORER_ADVANCED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced";
const ADVERTISING: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\AdvertisingInfo";
const PRIVACY_HKCU: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Privacy";
const CONTENT_DELIVERY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager";
const USER_PROFILE_ENGAGEMENT: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\UserProfileEngagement";
const LOCATION_USER: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\location";
const LOCATION_MACHINE: &str =
    "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\location";
const LOCATION_POLICY: &str = "SOFTWARE\\Policies\\Microsoft\\Windows\\LocationAndSensors";
const DATA_COLLECTION: &str = "SOFTWARE\\Policies\\Microsoft\\Windows\\DataCollection";
const SYSTEM_POLICY: &str = "SOFTWARE\\Policies\\Microsoft\\Windows\\System";
const COPILOT_POLICY: &str = "Software\\Policies\\Microsoft\\Windows\\WindowsCopilot";
const WINDOWS_AI_POLICY: &str = "SOFTWARE\\Policies\\Microsoft\\Windows\\WindowsAI";

const ADMIN_REASON: &str =
    "Bu ayar için yönetici izni gerekiyor. Uygulamayı yönetici olarak yeniden başlatın.";

#[derive(Debug, Clone, Copy)]
struct DwordTargetDef {
    hive: Hive,
    key: &'static str,
    name: &'static str,
    on: u32,
    off: u32,
}

#[derive(Debug, Clone, Copy)]
struct TextTargetDef {
    hive: Hive,
    key: &'static str,
    name: &'static str,
    on: &'static str,
    off: &'static str,
}

#[derive(Debug, Clone, Copy)]
enum PrivacyKind {
    Dwords(&'static [DwordTargetDef]),
    Texts(&'static [TextTargetDef]),
}

struct PrivacyDef {
    id: &'static str,
    group: &'static str,
    min_build: u32,
    requires_restart: bool,
    risk: &'static str,
    kind: PrivacyKind,
}

const SETTINGS: &[PrivacyDef] = &[
    PrivacyDef {
        id: "telemetry_diagnostic",
        group: "telemetry",
        min_build: 0,
        requires_restart: false,
        risk: "attention",
        kind: PrivacyKind::Dwords(&[DwordTargetDef {
            hive: Hive::Hklm,
            key: DATA_COLLECTION,
            name: "AllowTelemetry",
            on: 0,
            off: 1,
        }]),
    },
    PrivacyDef {
        id: "tailored_experiences",
        group: "telemetry",
        min_build: 0,
        requires_restart: false,
        risk: "safe",
        kind: PrivacyKind::Dwords(&[DwordTargetDef {
            hive: Hive::Hkcu,
            key: PRIVACY_HKCU,
            name: "TailoredExperiencesWithDiagnosticDataEnabled",
            on: 0,
            off: 1,
        }]),
    },
    PrivacyDef {
        id: "advertising_id",
        group: "advertising",
        min_build: 0,
        requires_restart: false,
        risk: "safe",
        kind: PrivacyKind::Dwords(&[DwordTargetDef {
            hive: Hive::Hkcu,
            key: ADVERTISING,
            name: "Enabled",
            on: 0,
            off: 1,
        }]),
    },
    PrivacyDef {
        id: "activity_history",
        group: "activity",
        min_build: 0,
        requires_restart: false,
        risk: "attention",
        kind: PrivacyKind::Dwords(&[
            DwordTargetDef {
                hive: Hive::Hklm,
                key: SYSTEM_POLICY,
                name: "EnableActivityFeed",
                on: 0,
                off: 1,
            },
            DwordTargetDef {
                hive: Hive::Hklm,
                key: SYSTEM_POLICY,
                name: "PublishUserActivities",
                on: 0,
                off: 1,
            },
            DwordTargetDef {
                hive: Hive::Hklm,
                key: SYSTEM_POLICY,
                name: "UploadUserActivities",
                on: 0,
                off: 1,
            },
        ]),
    },
    PrivacyDef {
        id: "app_launch_tracking",
        group: "activity",
        min_build: 0,
        requires_restart: false,
        risk: "safe",
        kind: PrivacyKind::Dwords(&[DwordTargetDef {
            hive: Hive::Hkcu,
            key: EXPLORER_ADVANCED,
            name: "Start_TrackProgs",
            on: 0,
            off: 1,
        }]),
    },
    PrivacyDef {
        id: "suggestions_tips",
        group: "suggestions",
        min_build: 0,
        requires_restart: false,
        risk: "safe",
        kind: PrivacyKind::Dwords(&[
            DwordTargetDef {
                hive: Hive::Hkcu,
                key: CONTENT_DELIVERY,
                name: "SubscribedContent-338388Enabled",
                on: 0,
                off: 1,
            },
            DwordTargetDef {
                hive: Hive::Hkcu,
                key: CONTENT_DELIVERY,
                name: "SubscribedContent-338389Enabled",
                on: 0,
                off: 1,
            },
            DwordTargetDef {
                hive: Hive::Hkcu,
                key: CONTENT_DELIVERY,
                name: "SubscribedContent-353694Enabled",
                on: 0,
                off: 1,
            },
            DwordTargetDef {
                hive: Hive::Hkcu,
                key: CONTENT_DELIVERY,
                name: "SubscribedContent-353696Enabled",
                on: 0,
                off: 1,
            },
            DwordTargetDef {
                hive: Hive::Hkcu,
                key: CONTENT_DELIVERY,
                name: "SoftLandingEnabled",
                on: 0,
                off: 1,
            },
            DwordTargetDef {
                hive: Hive::Hkcu,
                key: CONTENT_DELIVERY,
                name: "SilentInstalledAppsEnabled",
                on: 0,
                off: 1,
            },
        ]),
    },
    PrivacyDef {
        id: "settings_recommendations",
        group: "suggestions",
        min_build: 0,
        requires_restart: false,
        risk: "safe",
        kind: PrivacyKind::Dwords(&[
            DwordTargetDef {
                hive: Hive::Hkcu,
                key: USER_PROFILE_ENGAGEMENT,
                name: "ScoobeSystemSettingEnabled",
                on: 0,
                off: 1,
            },
            DwordTargetDef {
                hive: Hive::Hkcu,
                key: CONTENT_DELIVERY,
                name: "SystemPaneSuggestionsEnabled",
                on: 0,
                off: 1,
            },
        ]),
    },
    PrivacyDef {
        id: "location_user",
        group: "location",
        min_build: 0,
        requires_restart: false,
        risk: "attention",
        kind: PrivacyKind::Texts(&[TextTargetDef {
            hive: Hive::Hkcu,
            key: LOCATION_USER,
            name: "Value",
            on: "Deny",
            off: "Allow",
        }]),
    },
    PrivacyDef {
        id: "location_machine",
        group: "location",
        min_build: 0,
        requires_restart: false,
        risk: "attention",
        kind: PrivacyKind::Texts(&[TextTargetDef {
            hive: Hive::Hklm,
            key: LOCATION_MACHINE,
            name: "Value",
            on: "Deny",
            off: "Allow",
        }]),
    },
    PrivacyDef {
        id: "location_policy",
        group: "location",
        min_build: 0,
        requires_restart: false,
        risk: "attention",
        kind: PrivacyKind::Dwords(&[DwordTargetDef {
            hive: Hive::Hklm,
            key: LOCATION_POLICY,
            name: "DisableLocation",
            on: 1,
            off: 0,
        }]),
    },
    PrivacyDef {
        id: "copilot_policy",
        group: "ai",
        min_build: 22621,
        requires_restart: true,
        risk: "attention",
        kind: PrivacyKind::Dwords(&[DwordTargetDef {
            hive: Hive::Hkcu,
            key: COPILOT_POLICY,
            name: "TurnOffWindowsCopilot",
            on: 1,
            off: 0,
        }]),
    },
    PrivacyDef {
        id: "copilot_button",
        group: "ai",
        min_build: 22621,
        requires_restart: true,
        risk: "safe",
        kind: PrivacyKind::Dwords(&[DwordTargetDef {
            hive: Hive::Hkcu,
            key: EXPLORER_ADVANCED,
            name: "ShowCopilotButton",
            on: 0,
            off: 1,
        }]),
    },
    PrivacyDef {
        id: "recall_policy",
        group: "ai",
        min_build: 26100,
        requires_restart: true,
        risk: "attention",
        kind: PrivacyKind::Dwords(&[DwordTargetDef {
            hive: Hive::Hklm,
            key: WINDOWS_AI_POLICY,
            name: "DisableAIDataAnalysis",
            on: 1,
            off: 0,
        }]),
    },
    PrivacyDef {
        id: "click_to_do",
        group: "ai",
        min_build: 26100,
        requires_restart: true,
        risk: "attention",
        kind: PrivacyKind::Dwords(&[DwordTargetDef {
            hive: Hive::Hklm,
            key: WINDOWS_AI_POLICY,
            name: "DisableClickToDo",
            on: 1,
            off: 0,
        }]),
    },
];

#[derive(Debug, Clone, Serialize)]
pub struct PrivacySetting {
    pub id: String,
    pub group: String,
    pub enabled: bool,
    /// False when at least one underlying value is absent (Windows default).
    pub explicit: bool,
    pub supported: bool,
    pub reason: String,
    pub requires_admin: bool,
    pub requires_restart: bool,
    pub risk: String,
    pub min_build: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct PrivacyState {
    pub settings: Vec<PrivacySetting>,
    pub windows_build: u32,
    pub windows_edition: String,
    pub is_admin: bool,
}

fn find_def(id: &str) -> Option<&'static PrivacyDef> {
    SETTINGS.iter().find(|def| def.id == id)
}

fn build_support(def: &PrivacyDef, build: u32) -> (bool, String) {
    if def.min_build == 0 {
        return (true, String::new());
    }
    if build == 0 {
        return (
            false,
            "Windows sürümü algılanamadı; bu ayar devre dışı.".to_string(),
        );
    }
    if build < def.min_build {
        return (
            false,
            format!("Bu ayar Windows 11 (build {}+) gerektirir.", def.min_build),
        );
    }
    (true, String::new())
}

fn requires_admin(def: &PrivacyDef) -> bool {
    match def.kind {
        PrivacyKind::Dwords(targets) => targets.iter().any(|target| target.hive == Hive::Hklm),
        PrivacyKind::Texts(targets) => targets.iter().any(|target| target.hive == Hive::Hklm),
    }
}

fn decode_dword(entry: &RegistryValueBackup) -> Option<u32> {
    if !entry.value_existed || entry.data.len() < 4 {
        return None;
    }
    Some(u32::from_le_bytes([
        entry.data[0],
        entry.data[1],
        entry.data[2],
        entry.data[3],
    ]))
}

fn decode_text(entry: &RegistryValueBackup) -> Option<String> {
    if !entry.value_existed {
        return None;
    }
    let units: Vec<u16> = entry
        .data
        .chunks_exact(2)
        .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
        .collect();
    let end = units
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(units.len());
    Some(String::from_utf16_lossy(&units[..end]))
}

fn read_def(def: &PrivacyDef) -> ApiResult<(bool, bool)> {
    match def.kind {
        PrivacyKind::Dwords(targets) => {
            let mut all_on = true;
            let mut all_present = true;
            for target in targets {
                let entry = read_registry_value(target.hive, target.key, target.name)?;
                match decode_dword(&entry) {
                    Some(value) => {
                        if value != target.on {
                            all_on = false;
                        }
                    }
                    None => {
                        all_on = false;
                        all_present = false;
                    }
                }
            }
            Ok((all_on, all_present))
        }
        PrivacyKind::Texts(targets) => {
            let mut all_on = true;
            let mut all_present = true;
            for target in targets {
                let entry = read_registry_value(target.hive, target.key, target.name)?;
                match decode_text(&entry) {
                    Some(value) => {
                        if !value.eq_ignore_ascii_case(target.on) {
                            all_on = false;
                        }
                    }
                    None => {
                        all_on = false;
                        all_present = false;
                    }
                }
            }
            Ok((all_on, all_present))
        }
    }
}

fn build_writes(def: &PrivacyDef, enabled: bool) -> Vec<RegistryWrite> {
    match def.kind {
        PrivacyKind::Dwords(targets) => targets
            .iter()
            .map(|target| {
                let value = if enabled { target.on } else { target.off };
                write_dword(target.hive, target.key, target.name, value)
            })
            .collect(),
        PrivacyKind::Texts(targets) => targets
            .iter()
            .map(|target| {
                let value = if enabled { target.on } else { target.off };
                write_string(target.hive, target.key, target.name, value)
            })
            .collect(),
    }
}

pub fn state() -> ApiResult<PrivacyState> {
    let build = system::windows_build();
    let edition = system::windows_edition();
    let admin = is_admin();
    let mut settings = Vec::with_capacity(SETTINGS.len());

    for def in SETTINGS {
        let (build_ok, build_reason) = build_support(def, build);
        let needs_admin = requires_admin(def);
        let read = read_def(def);
        let (enabled, explicit) = match &read {
            Ok(value) => *value,
            Err(_) => (false, false),
        };

        let (supported, reason) = if !build_ok {
            (false, build_reason)
        } else if needs_admin && !admin {
            (false, ADMIN_REASON.to_string())
        } else {
            match &read {
                Ok(_) => (true, String::new()),
                Err(error) => (false, error.message.clone()),
            }
        };

        settings.push(PrivacySetting {
            id: def.id.to_string(),
            group: def.group.to_string(),
            enabled,
            explicit,
            supported,
            reason,
            requires_admin: needs_admin,
            requires_restart: def.requires_restart,
            risk: def.risk.to_string(),
            min_build: def.min_build,
        });
    }

    Ok(PrivacyState {
        settings,
        windows_build: build,
        windows_edition: edition,
        is_admin: admin,
    })
}

pub fn set(id: &str, enabled: bool) -> ApiResult<(ToolResult, Option<RollbackAction>)> {
    let def = find_def(id).ok_or_else(|| ApiError::validation("Bilinmeyen gizlilik ayarı."))?;
    let build = system::windows_build();
    let (build_ok, reason) = build_support(def, build);
    if !build_ok {
        return Err(ApiError::unsupported(reason));
    }
    if requires_admin(def) && !is_admin() {
        return Err(ApiError::admin(ADMIN_REASON));
    }

    let writes = build_writes(def, enabled);
    let started = Instant::now();
    let backups = prepare_and_apply(&writes)?;
    Ok((
        ToolResult::ok(
            "op.privacy",
            format!("{} = {enabled}", def.id),
            started.elapsed().as_millis() as u64,
        ),
        Some(RollbackAction::RegistryValues { entries: backups }),
    ))
}

pub fn risk_for(id: &str) -> &'static str {
    find_def(id).map(|def| def.risk).unwrap_or("attention")
}

#[cfg(test)]
mod tests {
    use super::*;
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    fn test_key() -> String {
        format!("Software\\WinCoreX-PrivacyTest-{}", uuid::Uuid::new_v4())
    }

    #[test]
    fn catalog_ids_are_unique() {
        let mut ids: Vec<&str> = SETTINGS.iter().map(|def| def.id).collect();
        let total = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), total);
    }

    #[test]
    fn requires_admin_matches_hives() {
        for def in SETTINGS {
            let expected = match def.kind {
                PrivacyKind::Dwords(targets) => targets.iter().any(|t| t.hive == Hive::Hklm),
                PrivacyKind::Texts(targets) => targets.iter().any(|t| t.hive == Hive::Hklm),
            };
            assert_eq!(requires_admin(def), expected, "{}", def.id);
        }
    }

    #[test]
    fn build_support_for_ai_features() {
        let copilot = find_def("copilot_policy").expect("copilot");
        assert!(!build_support(copilot, 19045).0);
        assert!(!build_support(copilot, 0).0);
        assert!(build_support(copilot, 22621).0);

        let recall = find_def("recall_policy").expect("recall");
        assert!(!build_support(recall, 22621).0);
        assert!(build_support(recall, 26100).0);

        let click = find_def("click_to_do").expect("click to do");
        assert!(!build_support(click, 26100 - 1).0);
        assert!(build_support(click, 26100).0);
    }

    #[test]
    fn decode_dword_and_text() {
        let dword = RegistryValueBackup {
            hive: "HKCU".to_string(),
            key: "Software\\Test".to_string(),
            name: "Flag".to_string(),
            key_existed: true,
            value_existed: true,
            vtype: 4,
            data: 2u32.to_le_bytes().to_vec(),
        };
        assert_eq!(decode_dword(&dword), Some(2));

        let text = RegistryValueBackup {
            hive: "HKCU".to_string(),
            key: "Software\\Test".to_string(),
            name: "Value".to_string(),
            key_existed: true,
            value_existed: true,
            vtype: 1,
            data: "Deny\0"
                .encode_utf16()
                .flat_map(|unit| unit.to_le_bytes())
                .collect(),
        };
        assert_eq!(decode_text(&text).as_deref(), Some("Deny"));

        let missing = RegistryValueBackup {
            hive: "HKCU".to_string(),
            key: "Software\\Test".to_string(),
            name: "Missing".to_string(),
            key_existed: false,
            value_existed: false,
            vtype: 0,
            data: Vec::new(),
        };
        assert_eq!(decode_dword(&missing), None);
        assert_eq!(decode_text(&missing), None);
    }

    #[test]
    fn read_and_decode_hkcu_value() {
        let key = test_key();
        let root = RegKey::predef(HKEY_CURRENT_USER);
        let (subkey, _) = root.create_subkey(&key).expect("create test key");
        subkey.set_value("Flag", &7u32).expect("set dword");
        subkey.set_value("Text", &"Deny").expect("set text");

        let dword = read_registry_value(Hive::Hkcu, &key, "Flag").expect("read dword");
        assert!(dword.value_existed);
        assert_eq!(decode_dword(&dword), Some(7));

        let text = read_registry_value(Hive::Hkcu, &key, "Text").expect("read text");
        assert_eq!(decode_text(&text).as_deref(), Some("Deny"));

        let missing = read_registry_value(Hive::Hkcu, &key, "Missing").expect("read missing");
        assert!(!missing.value_existed);
        assert_eq!(decode_dword(&missing), None);

        let _ = root.delete_subkey_all(&key);
    }

    #[test]
    fn read_hklm_value_returns_exact_data() {
        let entry = read_registry_value(
            Hive::Hklm,
            "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
            "CurrentBuildNumber",
        )
        .expect("read HKLM build");
        assert!(entry.key_existed, "HKLM CurrentVersion key must exist");
        assert!(entry.value_existed, "CurrentBuildNumber must exist");
        let build = decode_text(&entry).expect("decode build");
        assert!(build.parse::<u32>().is_ok(), "build must be numeric");
    }

    #[test]
    fn unknown_setting_is_rejected() {
        let error = set("does_not_exist", true).expect_err("unknown privacy setting");
        assert_eq!(error.code, "invalid_input");
    }

    #[test]
    fn failed_apply_rolls_back_partial_changes() {
        let key = test_key();
        let valid = write_dword(Hive::Hkcu, &key, "Added", 1);
        let invalid = write_dword(Hive::Hkcu, &key, &"A".repeat(20_000), 1);

        let error = prepare_and_apply(&[valid, invalid]).expect_err("second write must fail");
        assert_eq!(error.code, "registry_write_failed");

        let root = RegKey::predef(HKEY_CURRENT_USER);
        assert!(
            root.open_subkey(&key).is_err(),
            "partial privacy change must be rolled back"
        );
    }

    #[test]
    fn translations_cover_privacy_keys() {
        let source = include_str!("../../src/lib/i18n.tsx");
        let setting_ids = [
            "telemetry_diagnostic",
            "tailored_experiences",
            "advertising_id",
            "activity_history",
            "app_launch_tracking",
            "suggestions_tips",
            "settings_recommendations",
            "location_user",
            "location_machine",
            "location_policy",
            "copilot_policy",
            "copilot_button",
            "recall_policy",
            "click_to_do",
        ];
        let mut keys: Vec<String> = vec![
            "nav.privacy",
            "privacy.title",
            "privacy.subtitle",
            "privacy.group.telemetry",
            "privacy.group.telemetryDesc",
            "privacy.group.advertising",
            "privacy.group.advertisingDesc",
            "privacy.group.activity",
            "privacy.group.activityDesc",
            "privacy.group.suggestions",
            "privacy.group.suggestionsDesc",
            "privacy.group.location",
            "privacy.group.locationDesc",
            "privacy.group.ai",
            "privacy.group.aiDesc",
            "privacy.on",
            "privacy.off",
            "privacy.default",
            "privacy.unsupported",
            "privacy.restart",
            "privacy.adminRequired",
            "privacy.impact",
            "privacy.restartImpact",
            "privacy.applied",
            "privacy.failed",
            "privacy.loadFailed",
            "privacy.build",
            "privacy.edition",
            "privacy.admin",
            "privacy.telemetryNotice",
            "privacy.aiNotice",
            "privacy.policyNote",
            "privacy.adminNotice",
            "privacy.relaunch",
            "privacy.relaunchImpact",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        for id in setting_ids {
            keys.push(format!("privacy.setting.{id}.label"));
            keys.push(format!("privacy.setting.{id}.desc"));
        }

        for key in &keys {
            let needle = format!("\"{key}\"");
            let start = source
                .find(&needle)
                .unwrap_or_else(|| panic!("missing translation key: {key}"));
            let after = &source[start + needle.len()..];
            let end = after.find("\n  \"").unwrap_or(after.len());
            let body = &after[..end];
            assert!(body.contains("tr:"), "missing tr for {key}");
            assert!(body.contains("en:"), "missing en for {key}");
        }
    }

    #[test]
    fn profile_visibility_and_onboarding_consistency() {
        // Recovery Stage A: Privacy/Personalization pages are removed from
        // all profiles and must not be registered as pages.
        let profiles = include_str!("../../src/lib/profiles.ts");
        assert!(
            !profiles.contains("\"privacy\""),
            "privacy page must not be registered"
        );
        assert!(!profiles.contains("\"personalization\""));
        assert!(profiles.contains("\"power_mode\""));
        assert!(
            profiles.contains("export function visiblePagesFor"),
            "profiles must expose visiblePagesFor"
        );

        let onboarding = include_str!("../../src/components/ProfileOnboarding.tsx");
        assert!(
            !onboarding.contains("const profileModules"),
            "onboarding must not keep a stale hardcoded module list"
        );
        assert!(
            onboarding.contains("visiblePagesFor"),
            "onboarding must derive modules from profile visibility"
        );
    }
}

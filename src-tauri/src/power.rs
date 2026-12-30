use crate::error::{ApiError, ApiResult};
use crate::powershell::{is_admin, quote_ps, run_script};
use crate::storage::RollbackAction;
use crate::types::ToolResult;
use serde::{Deserialize, Serialize};
use std::time::Instant;

/// Template GUID for the hidden Ultimate Performance power scheme.
pub const ULTIMATE_TEMPLATE_GUID: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";

const LIST_SCRIPT: &str = r#"$plans = @()
$lines = @(& powercfg.exe /list 2>&1)
foreach ($line in $lines) {
  $text = [string]$line
  $found = [regex]::Match($text, '([0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12})\s+\((.*?)\)\s*(\*)?\s*$')
  if ($found.Success) {
    $plans += [pscustomobject]@{
      guid = $found.Groups[1].Value.ToLowerInvariant()
      name = $found.Groups[2].Value.Trim()
      is_active = ($found.Groups[3].Value -eq '*')
    }
  }
}
if ($plans.Count -eq 0) { throw 'No power plans were reported by powercfg.' }
$plans | ConvertTo-Json -Depth 3 -Compress
"#;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerPlan {
    pub guid: String,
    pub name: String,
    pub is_active: bool,
}

/// Strictly validates and normalizes a power plan GUID before it can be used in
/// a PowerShell template.
pub fn normalize_guid(guid: &str) -> ApiResult<String> {
    let normalized = guid.trim().to_ascii_lowercase();
    let valid = normalized.len() == 36
        && normalized.chars().enumerate().all(|(index, character)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                character == '-'
            } else {
                character.is_ascii_hexdigit()
            }
        });
    if !valid {
        return Err(ApiError::validation("Geçersiz güç planı GUID'si."));
    }
    Ok(normalized)
}

fn extract_plan_json(output: &str) -> ApiResult<&str> {
    let start = output
        .find(['[', '{'])
        .ok_or_else(|| ApiError::new("parse_error", "Güç planı listesi okunamadı."))?;
    let closing = if output[start..].starts_with('[') {
        ']'
    } else {
        '}'
    };
    let end = output
        .rfind(closing)
        .filter(|end| *end >= start)
        .ok_or_else(|| ApiError::new("parse_error", "Güç planı listesi okunamadı."))?;
    Ok(&output[start..=end])
}

fn parse_plan_json(output: &str) -> ApiResult<Vec<PowerPlan>> {
    let json = extract_plan_json(output)?;
    let value: serde_json::Value = serde_json::from_str(json).map_err(|error| {
        ApiError::new("parse_error", "Güç planı listesi okunamadı.").with_detail(error.to_string())
    })?;
    let values: Vec<&serde_json::Value> = match &value {
        serde_json::Value::Array(items) => items.iter().collect(),
        serde_json::Value::Object(_) => vec![&value],
        _ => {
            return Err(ApiError::new(
                "parse_error",
                "Güç planı listesi beklenen biçimde değil.",
            ))
        }
    };
    let mut plans = Vec::with_capacity(values.len());
    for item in values {
        let raw: PowerPlan = serde_json::from_value(item.clone()).map_err(|error| {
            ApiError::new("parse_error", "Güç planı kaydı okunamadı.")
                .with_detail(error.to_string())
        })?;
        let name = raw.name.trim().to_string();
        if name.is_empty() {
            return Err(ApiError::new(
                "parse_error",
                "Güç planı adı okunamadı.",
            ));
        }
        plans.push(PowerPlan {
            guid: normalize_guid(&raw.guid)?,
            name,
            is_active: raw.is_active,
        });
    }
    if plans.is_empty() {
        return Err(ApiError::new(
            "parse_error",
            "Güç planı listesi boş döndü.",
        ));
    }
    Ok(plans)
}

pub fn list() -> ApiResult<Vec<PowerPlan>> {
    let output = run_script(LIST_SCRIPT, false, 60)?;
    parse_plan_json(&output)
}

pub fn active() -> ApiResult<PowerPlan> {
    let plans = list()?;
    plans
        .into_iter()
        .find(|plan| plan.is_active)
        .ok_or_else(|| {
            ApiError::new(
                "no_active_power_plan",
                "Etkin güç planı belirlenemedi.",
            )
        })
}

fn find_plan<'a>(plans: &'a [PowerPlan], guid: &str) -> ApiResult<&'a PowerPlan> {
    plans
        .iter()
        .find(|plan| plan.guid == guid)
        .ok_or_else(|| ApiError::new("unknown_power_plan", "Seçilen güç planı bulunamadı."))
}

fn is_admin_required_error(error: &ApiError) -> bool {
    let mut text = format!(
        "{} {}",
        error.message,
        error.detail.clone().unwrap_or_default()
    )
    .to_lowercase();
    if error.admin_required == Some(true) || error.code == "admin_required" {
        return true;
    }
    let _ = &mut text;
    [
        "access is denied",
        "erişim engellendi",
        "erişim reddedildi",
        "requires elevation",
        "yönetici izni",
        "yönetici olarak",
        "elevation",
    ]
    .iter()
    .any(|needle| text.contains(needle))
}

fn activation_script(guid: &str) -> String {
    format!(
        "& powercfg.exe /setactive {}\nif ($LASTEXITCODE -ne 0) {{ throw 'Power plan could not be activated.' }}\n",
        quote_ps(guid)
    )
}

fn activate_guid(guid: &str) -> ApiResult<()> {
    let script = activation_script(guid);
    // First attempt without elevation: changing the active scheme normally
    // works for a standard user. Only ask Windows for elevation when the
    // backend reports that it is actually required.
    match run_script(&script, false, 60) {
        Ok(_) => Ok(()),
        Err(error) if !is_admin() && is_admin_required_error(&error) => {
            run_script(&script, true, 120).map(|_| ())
        }
        Err(error) => Err(error),
    }
}

/// Activates an existing plan by GUID. Used by both the setter and rollback.
pub fn activate(guid: &str) -> ApiResult<PowerPlan> {
    let normalized = normalize_guid(guid)?;
    let plans = list()?;
    let target = find_plan(&plans, &normalized)?.clone();
    activate_guid(&normalized)?;
    let refreshed = list()?;
    if !refreshed
        .iter()
        .any(|plan| plan.guid == normalized && plan.is_active)
    {
        return Err(ApiError::new(
            "power_plan_not_applied",
            "Güç planı etkinleştirilemedi.",
        ));
    }
    Ok(target)
}

/// Activates a validated plan and returns a rollback action that records the
/// previously active plan GUID and name.
pub fn set_active(guid: &str) -> ApiResult<(ToolResult, Option<RollbackAction>)> {
    let normalized = normalize_guid(guid)?;
    let started = Instant::now();
    let plans = list()?;
    let target = find_plan(&plans, &normalized)?.clone();
    let current = plans.iter().find(|plan| plan.is_active).ok_or_else(|| {
        ApiError::new("no_active_power_plan", "Etkin güç planı belirlenemedi.")
    })?;

    if current.guid == target.guid {
        return Ok((
            ToolResult::ok(
                "op.power_plan",
                format!("{} zaten etkin.", target.name),
                started.elapsed().as_millis() as u64,
            ),
            None,
        ));
    }

    activate_guid(&normalized)?;
    let refreshed = list()?;
    if !refreshed
        .iter()
        .any(|plan| plan.guid == normalized && plan.is_active)
    {
        return Err(ApiError::new(
            "power_plan_not_applied",
            "Güç planı etkinleştirilemedi.",
        ));
    }

    let rollback = RollbackAction::PowerPlan {
        previous_guid: current.guid.clone(),
        previous_name: current.name.clone(),
    };
    Ok((
        ToolResult::ok(
            "op.power_plan",
            format!("Güç planı değiştirildi: {} -> {}", current.name, target.name),
            started.elapsed().as_millis() as u64,
        ),
        Some(rollback),
    ))
}

fn is_ultimate_plan(plan: &PowerPlan) -> bool {
    let name = plan.name.to_lowercase();
    plan.guid == ULTIMATE_TEMPLATE_GUID
        || name.contains("ultimate")
        || name.contains("nihai performans")
}

fn ensure_create_allowed(admin: bool, already_exists: bool) -> ApiResult<()> {
    if !already_exists && !admin {
        return Err(ApiError::admin(
            "Ultimate Performance planını oluşturmak için yönetici izni gerekiyor.",
        ));
    }
    Ok(())
}

/// Creates the Ultimate Performance plan when it is missing and returns its
/// GUID. Fails closed when the process is not elevated.
pub fn ensure_ultimate() -> ApiResult<String> {
    let before = list()?;
    let existing = before.iter().find(|plan| is_ultimate_plan(plan));
    ensure_create_allowed(is_admin(), existing.is_some())?;
    if let Some(plan) = existing {
        return Ok(plan.guid.clone());
    }

    let script = format!(
        "& powercfg.exe -duplicatescheme {}\nif ($LASTEXITCODE -ne 0) {{ throw 'Ultimate Performance plan could not be created.' }}\n",
        ULTIMATE_TEMPLATE_GUID
    );
    run_script(&script, true, 120)?;

    let after = list()?;
    let created = after
        .iter()
        .find(|plan| !before.iter().any(|old| old.guid == plan.guid) && is_ultimate_plan(plan))
        .or_else(|| {
            after
                .iter()
                .find(|plan| !before.iter().any(|old| old.guid == plan.guid))
        })
        .ok_or_else(|| {
            ApiError::new(
                "power_plan_create_failed",
                "Ultimate Performance planı oluşturulamadı.",
            )
        })?;
    Ok(created.guid.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(guid: &str, name: &str, is_active: bool) -> PowerPlan {
        PowerPlan {
            guid: guid.to_string(),
            name: name.to_string(),
            is_active,
        }
    }

    #[test]
    fn parse_plan_json_handles_object_and_array_shape() {
        let single = r#"{"guid":"381B4222-F694-41F0-9685-FF5BB260DF2E","name":"Dengeli","is_active":true}"#;
        let parsed = parse_plan_json(single).expect("single plan");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].guid, "381b4222-f694-41f0-9685-ff5bb260df2e");
        assert_eq!(parsed[0].name, "Dengeli");
        assert!(parsed[0].is_active);

        let array = r#"[
            {"guid":"381b4222-f694-41f0-9685-ff5bb260df2e","name":"Dengeli","is_active":false},
            {"guid":"8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c","name":"Yüksek Performans","is_active":true}
        ]"#;
        let parsed = parse_plan_json(array).expect("plan array");
        assert_eq!(parsed.len(), 2);
        assert!(!parsed[0].is_active);
        assert!(parsed[1].is_active);
        assert_eq!(parsed[1].name, "Yüksek Performans");
    }

    #[test]
    fn normalize_guid_rejects_invalid_values() {
        assert_eq!(
            normalize_guid(" 381B4222-F694-41F0-9685-FF5BB260DF2E ").expect("valid guid"),
            "381b4222-f694-41f0-9685-ff5bb260df2e"
        );
        assert!(normalize_guid("not-a-guid").is_err());
        assert!(normalize_guid("381b4222-f694-41f0-9685-ff5bb260df2e; calc").is_err());
        assert!(normalize_guid("381b4222f69441f09685ff5bb260df2e").is_err());
    }

    #[test]
    fn unknown_guid_is_rejected_before_activation() {
        let plans = vec![sample(
            "381b4222-f694-41f0-9685-ff5bb260df2e",
            "Dengeli",
            true,
        )];
        let error = find_plan(&plans, "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c")
            .expect_err("unknown guid must be rejected");
        assert_eq!(error.code, "unknown_power_plan");
    }

    #[test]
    fn ultimate_creation_fails_closed_for_non_admin() {
        let error = ensure_create_allowed(false, false)
            .expect_err("non-admin must not create the plan");
        assert_eq!(error.code, "admin_required");
        assert!(ensure_create_allowed(false, true).is_ok());
        assert!(ensure_create_allowed(true, false).is_ok());
    }

    #[test]
    fn ultimate_plan_is_detected_by_localized_name_or_template_guid() {
        assert!(is_ultimate_plan(&sample(
            "2fcf0582-1aaf-4e29-8c6c-bb64da50f058",
            "Nihai Performans",
            true
        )));
        assert!(is_ultimate_plan(&sample(
            "00000000-0000-0000-0000-000000000000",
            "Ultimate Performance",
            false
        )));
        assert!(is_ultimate_plan(&sample(ULTIMATE_TEMPLATE_GUID, "Any", false)));
        assert!(!is_ultimate_plan(&sample(
            "381b4222-f694-41f0-9685-ff5bb260df2e",
            "Dengeli",
            true
        )));
    }
}

use crate::error::{ApiError, ApiResult};
use crate::powershell::{is_admin, open_path, quote_ps, run_script};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

const MAX_IDENTIFIER: usize = 300;

/// Package identities that must never be removed: Store, App Installer, the
/// Windows shell/Start/Search, Settings, Windows Security, WebView2 and the
/// common framework/runtime dependencies.
const PROTECTED_IDENTITIES: &[&str] = &[
    "microsoft.windowsstore",
    "microsoft.storepurchaseapp",
    "microsoft.desktopappinstaller",
    "microsoft.windows.sechealthui",
    "microsoft.sechealthui",
    "windows.immersivecontrolpanel",
    "microsoft.windows.shellexperiencehost",
    "microsoft.windows.startmenuexperiencehost",
    "microsoft.windows.search",
    "microsoft.windows.cortana",
    "microsoft.win32webviewhost",
    "microsoft.windows.webview2",
    "microsoft.ui.xaml",
    "microsoft.vclibs",
    "microsoft.net.native",
    "microsoft.windowsappruntime",
    "microsoft.windows.appruntime",
    "microsoft.aad.brokerplugin",
    "microsoft.accountscontrol",
    "microsoft.lockapp",
    "microsoft.windows.cloudexperiencehost",
    "microsoft.windows.secureassessmentbrowser",
];

/// Conservative OEM publisher/vendor markers. Classification also requires
/// package identity and signature metadata, never the display name alone.
const OEM_MARKERS: &[&str] = &[
    "dell",
    "hewlett-packard",
    "hp inc",
    "lenovo",
    "acer",
    "asustek",
    "asus",
    "samsung",
    "micro-star",
    "msi",
    "toshiba",
    "sony",
    "lg electronics",
    "intel",
    "realtek",
    "qualcomm",
    "advanced micro devices",
    "nvidia",
    "broadcom",
    "rivet networks",
    "synaptics",
    "waves audio",
    "dolby",
    "cyberlink",
    "wildtangent",
];

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPackage {
    #[serde(default)]
    name: String,
    #[serde(default)]
    package_name: String,
    #[serde(default)]
    package_full_name: String,
    #[serde(default)]
    package_family_name: String,
    #[serde(default)]
    publisher: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    architecture: String,
    #[serde(default)]
    is_framework: bool,
    #[serde(default)]
    non_removable: bool,
    #[serde(default)]
    signature_kind: String,
    #[serde(default)]
    install_location: String,
    #[serde(default)]
    is_bundle: bool,
    #[serde(default)]
    dependencies: Vec<String>,
    #[serde(default)]
    users: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct RawInventory {
    #[serde(default)]
    current: Vec<RawPackage>,
    #[serde(default)]
    all_users: Vec<RawPackage>,
    #[serde(default)]
    provisioned: Vec<RawPackage>,
    #[serde(default)]
    all_users_ok: bool,
    #[serde(default)]
    provisioned_ok: bool,
    #[serde(default)]
    errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppxPackage {
    pub name: String,
    pub package_name: String,
    pub package_full_name: String,
    pub package_family_name: String,
    pub publisher: String,
    pub version: String,
    pub architecture: String,
    pub is_framework: bool,
    pub non_removable: bool,
    pub signature_kind: String,
    pub install_location: String,
    pub is_bundle: bool,
    pub installed_current_user: bool,
    pub installed_all_users: bool,
    pub provisioned: bool,
    pub users: Vec<String>,
    pub scope: String,
    pub category: String,
    pub removable: bool,
    pub protected_reason: String,
    pub restore: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppxInventory {
    pub packages: Vec<AppxPackage>,
    pub is_admin: bool,
    pub all_users_available: bool,
    pub provisioned_available: bool,
    pub errors: Vec<String>,
    pub scanned_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppxRemovalTarget {
    pub package_full_name: String,
    pub package_family_name: String,
    pub package_name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppxRemovalItem {
    pub package_full_name: String,
    pub package_family_name: String,
    pub name: String,
    pub success: bool,
    pub verified: bool,
    pub error: String,
    pub restore: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppxRemovalResult {
    pub scope: String,
    pub items: Vec<AppxRemovalItem>,
    pub restore_point_created: bool,
    pub restore_point_error: String,
    pub removed_count: usize,
    pub failed_count: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawRemoval {
    identifier: String,
    success: bool,
    #[serde(default)]
    error: String,
    #[serde(default)]
    verified: bool,
}

#[derive(Debug, Clone)]
struct ValidTarget {
    identifier: String,
    package_full_name: String,
    package_family_name: String,
    name: String,
    restore: String,
}

fn identity_from_family(family: &str) -> String {
    family
        .split('_')
        .next()
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn package_identity(package: &AppxPackage) -> String {
    let from_family = identity_from_family(&package.package_family_name);
    if from_family.is_empty() {
        package.package_name.trim().to_string()
    } else {
        from_family
    }
}

fn identity_matches(identity: &str, protected: &str) -> bool {
    identity == protected
        || identity.starts_with(&format!("{protected}."))
        || identity.starts_with(&format!("{protected}-"))
}

fn valid_identifier(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty()
        && trimmed.len() <= MAX_IDENTIFIER
        && trimmed
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
}

fn scope_requires_admin(scope: &str) -> bool {
    scope == "all_users" || scope == "provisioned"
}

fn package_key(raw: &RawPackage) -> String {
    if !raw.package_family_name.trim().is_empty() {
        raw.package_family_name.trim().to_lowercase()
    } else if !raw.package_full_name.trim().is_empty() {
        raw.package_full_name.trim().to_lowercase()
    } else {
        raw.package_name.trim().to_lowercase()
    }
}

fn collect_dependencies(raw: &RawPackage, set: &mut HashSet<String>) {
    for dependency in &raw.dependencies {
        let value = dependency.trim().to_lowercase();
        if !value.is_empty() {
            set.insert(value);
        }
    }
}

fn base_package(raw: &RawPackage) -> AppxPackage {
    let name = if raw.name.trim().is_empty() {
        raw.package_name.trim().to_string()
    } else {
        raw.name.trim().to_string()
    };
    let package_name = if raw.package_name.trim().is_empty() {
        identity_from_family(&raw.package_family_name)
    } else {
        raw.package_name.trim().to_string()
    };
    AppxPackage {
        name,
        package_name,
        package_full_name: raw.package_full_name.trim().to_string(),
        package_family_name: raw.package_family_name.trim().to_string(),
        publisher: raw.publisher.trim().to_string(),
        version: raw.version.trim().to_string(),
        architecture: raw.architecture.trim().to_string(),
        is_framework: raw.is_framework,
        non_removable: raw.non_removable,
        signature_kind: raw.signature_kind.trim().to_string(),
        install_location: raw.install_location.trim().to_string(),
        is_bundle: raw.is_bundle,
        installed_current_user: false,
        installed_all_users: false,
        provisioned: false,
        users: Vec::new(),
        scope: "provisioned".to_string(),
        category: "unknown".to_string(),
        removable: false,
        protected_reason: String::new(),
        restore: "not_restorable".to_string(),
    }
}

fn merge_raw(entry: &mut AppxPackage, raw: &RawPackage) {
    if entry.name.trim().is_empty() && !raw.name.trim().is_empty() {
        entry.name = raw.name.trim().to_string();
    }
    if entry.package_name.trim().is_empty() && !raw.package_name.trim().is_empty() {
        entry.package_name = raw.package_name.trim().to_string();
    }
    if entry.package_full_name.trim().is_empty() {
        entry.package_full_name = raw.package_full_name.trim().to_string();
    }
    if entry.package_family_name.trim().is_empty() {
        entry.package_family_name = raw.package_family_name.trim().to_string();
    }
    if entry.publisher.trim().is_empty() {
        entry.publisher = raw.publisher.trim().to_string();
    }
    if entry.version.trim().is_empty() {
        entry.version = raw.version.trim().to_string();
    }
    if entry.architecture.trim().is_empty() {
        entry.architecture = raw.architecture.trim().to_string();
    }
    if entry.signature_kind.trim().is_empty() {
        entry.signature_kind = raw.signature_kind.trim().to_string();
    }
    if entry.install_location.trim().is_empty() {
        entry.install_location = raw.install_location.trim().to_string();
    }
    entry.is_framework |= raw.is_framework;
    entry.non_removable |= raw.non_removable;
    entry.is_bundle |= raw.is_bundle;
}

fn classify_package(package: &mut AppxPackage, dependencies: &HashSet<String>) {
    let identity = package_identity(package).to_lowercase();
    let publisher = package.publisher.to_lowercase();
    let signature = package.signature_kind.to_lowercase();
    let is_dependency = dependencies.contains(&package.package_full_name.to_lowercase());
    let protected_identity = PROTECTED_IDENTITIES
        .iter()
        .any(|protected| identity_matches(&identity, protected));
    let oem_marker = OEM_MARKERS
        .iter()
        .any(|marker| publisher.contains(marker) || identity.contains(marker));

    package.category = if package.is_framework || is_dependency {
        "framework"
    } else if package.non_removable || protected_identity {
        "system"
    } else if oem_marker {
        "oem"
    } else {
        "optional"
    }
    .to_string();

    package.protected_reason = if package.is_framework {
        "Çerçeve paketi".to_string()
    } else if is_dependency {
        "Başka bir paketin bağımlılığı".to_string()
    } else if package.non_removable {
        "Windows tarafından kaldırılamaz olarak işaretlenmiş".to_string()
    } else if protected_identity {
        "Korunan Windows bileşeni".to_string()
    } else {
        String::new()
    };
    package.removable = package.protected_reason.is_empty();

    package.restore = if signature == "store" {
        "restore_available"
    } else if package.category == "optional" {
        "conditional_restore"
    } else {
        "not_restorable"
    }
    .to_string();
}

fn build_inventory(raw: RawInventory, admin: bool) -> AppxInventory {
    let mut dependencies: HashSet<String> = HashSet::new();
    for package in raw.current.iter().chain(raw.all_users.iter()) {
        collect_dependencies(package, &mut dependencies);
    }

    let mut map: BTreeMap<String, AppxPackage> = BTreeMap::new();

    for raw_package in &raw.current {
        let entry = map
            .entry(package_key(raw_package))
            .or_insert_with(|| base_package(raw_package));
        entry.installed_current_user = true;
        entry.scope = "user".to_string();
        merge_raw(entry, raw_package);
    }
    for raw_package in &raw.all_users {
        let entry = map
            .entry(package_key(raw_package))
            .or_insert_with(|| base_package(raw_package));
        entry.installed_all_users = true;
        if !entry.installed_current_user {
            entry.scope = "all_users".to_string();
        }
        merge_raw(entry, raw_package);
        for user in &raw_package.users {
            if !user.trim().is_empty() && !entry.users.iter().any(|value| value == user) {
                entry.users.push(user.clone());
            }
        }
    }
    for raw_package in &raw.provisioned {
        let entry = map
            .entry(package_key(raw_package))
            .or_insert_with(|| base_package(raw_package));
        entry.provisioned = true;
        if !entry.installed_current_user && !entry.installed_all_users {
            entry.scope = "provisioned".to_string();
        }
        merge_raw(entry, raw_package);
    }

    let mut packages: Vec<AppxPackage> = map.into_values().collect();
    for package in &mut packages {
        classify_package(package, &dependencies);
    }
    packages.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then(left.package_family_name.cmp(&right.package_family_name))
    });

    AppxInventory {
        packages,
        is_admin: admin,
        all_users_available: raw.all_users_ok,
        provisioned_available: raw.provisioned_ok,
        errors: raw.errors,
        scanned_at: crate::storage::now(),
    }
}

fn inventory_script(admin: bool) -> String {
    format!(
        r#"
$ErrorActionPreference = 'Stop'
$includeAll = {include_all}
$includeProvisioned = {include_provisioned}
$errors = @()
$startApps = @(Get-StartApps -ErrorAction SilentlyContinue)
function Get-WinCoreDisplayName($pkg) {{
  $family = [string]$pkg.PackageFamilyName
  if ($family) {{
    $hit = $startApps | Where-Object {{ $_.AppID -like ($family + '!*') }} | Select-Object -First 1
    if ($hit -and -not [string]::IsNullOrWhiteSpace($hit.Name)) {{ return [string]$hit.Name }}
  }}
  return [string]$pkg.Name
}}
function Resolve-WinCoreSid($sid) {{
  try {{ return (New-Object System.Security.Principal.SecurityIdentifier($sid)).Translate([System.Security.Principal.NTAccount]).Value }} catch {{ return $sid }}
}}
function New-WinCorePackage($pkg) {{
  $deps = @()
  try {{ $deps = @($pkg.Dependencies | ForEach-Object {{ [string]$_.PackageFullName }}) }} catch {{}}
  [pscustomobject]@{{
    name = (Get-WinCoreDisplayName $pkg)
    packageName = [string]$pkg.Name
    packageFullName = [string]$pkg.PackageFullName
    packageFamilyName = [string]$pkg.PackageFamilyName
    publisher = [string]$pkg.Publisher
    version = [string]$pkg.Version
    architecture = [string]$pkg.Architecture
    isFramework = [bool]$pkg.IsFramework
    nonRemovable = [bool]$pkg.NonRemovable
    signatureKind = [string]$pkg.SignatureKind
    installLocation = [string]$pkg.InstallLocation
    isBundle = [bool]$pkg.IsBundle
    dependencies = @($deps)
  }}
}}
$current = @(Get-AppxPackage -ErrorAction Stop | ForEach-Object {{ New-WinCorePackage $_ }})
$allUsers = @()
$allUsersOk = $false
if ($includeAll) {{
  try {{
    $allUsers = @(Get-AppxPackage -AllUsers -ErrorAction Stop | ForEach-Object {{
      $item = New-WinCorePackage $_
      $users = @()
      try {{ $users = @($_.PackageUserInformation | ForEach-Object {{ Resolve-WinCoreSid ([string]$_.UserSecurityId) }}) }} catch {{}}
      $item | Add-Member -NotePropertyName users -NotePropertyValue @($users) -Force
      $item
    }})
    $allUsersOk = $true
  }} catch {{ $errors += ('allUsers: ' + $_.Exception.Message) }}
}}
$provisioned = @()
$provisionedOk = $false
if ($includeProvisioned) {{
  try {{
    $provisioned = @(Get-AppxProvisionedPackage -Online -ErrorAction Stop | ForEach-Object {{
      $pkName = [string]$_.PackageName
      $pubId = [string]$_.PublisherId
      $family = if ($pkName -and $pubId) {{ $pkName + '_' + $pubId }} else {{ '' }}
      [pscustomobject]@{{
        name = [string]$_.DisplayName
        packageName = $pkName
        packageFullName = [string]$_.PackageFullName
        packageFamilyName = $family
        publisher = $pubId
        version = [string]$_.Version
        architecture = [string]$_.Architecture
        isFramework = $false
        nonRemovable = $false
        signatureKind = 'Provisioned'
        installLocation = ''
        isBundle = $false
        dependencies = @()
      }}
    }})
    $provisionedOk = $true
  }} catch {{ $errors += ('provisioned: ' + $_.Exception.Message) }}
}}
[pscustomobject]@{{
  current = @($current)
  allUsers = @($allUsers)
  provisioned = @($provisioned)
  allUsersOk = $allUsersOk
  provisionedOk = $provisionedOk
  errors = @($errors)
}} | ConvertTo-Json -Depth 6 -Compress
"#,
        include_all = if admin { "$true" } else { "$false" },
        include_provisioned = if admin { "$true" } else { "$false" },
    )
}

pub fn inventory() -> ApiResult<AppxInventory> {
    let admin = is_admin();
    let script = inventory_script(admin);
    let output = run_script(&script, false, 300)?;
    let json = crate::system::extract_json(&output)?;
    let raw: RawInventory = serde_json::from_str(&json).map_err(|error| {
        ApiError::new("parse_error", "Uygulama envanteri okunamadı.").with_detail(error.to_string())
    })?;
    Ok(build_inventory(raw, admin))
}

fn removal_script(targets: &[ValidTarget], scope: &str) -> String {
    let list = targets
        .iter()
        .map(|target| quote_ps(&target.identifier))
        .collect::<Vec<_>>()
        .join(",");
    let removal = match scope {
        "provisioned" => {
            "Remove-AppxProvisionedPackage -Online -PackageName $target -ErrorAction Stop"
        }
        "all_users" => "Remove-AppxPackage -Package $target -AllUsers -ErrorAction Stop",
        _ => "Remove-AppxPackage -Package $target -ErrorAction Stop",
    };
    let verify = match scope {
        "provisioned" => {
            "Get-AppxProvisionedPackage -Online -ErrorAction SilentlyContinue | ForEach-Object { [string]$_.PackageName }"
        }
        "all_users" => {
            "Get-AppxPackage -AllUsers -ErrorAction SilentlyContinue | ForEach-Object { [string]$_.PackageFullName }"
        }
        _ => {
            "Get-AppxPackage -ErrorAction SilentlyContinue | ForEach-Object { [string]$_.PackageFullName }"
        }
    };
    format!(
        r#"
$ErrorActionPreference = 'Continue'
$targets = @({list})
$results = @()
foreach ($target in $targets) {{
  $success = $false
  $errorText = ''
  try {{
    {removal}
    $success = $true
  }} catch {{
    $errorText = $_.Exception.Message
  }}
  $results += [pscustomobject]@{{ identifier = $target; success = $success; error = $errorText }}
}}
$present = @({verify})
$final = @()
foreach ($item in $results) {{
  $final += [pscustomobject]@{{
    identifier = $item.identifier
    success = $item.success
    error = $item.error
    verified = (-not ($present -contains $item.identifier))
  }}
}}
$final | ConvertTo-Json -Depth 4 -Compress
"#,
        list = list,
        removal = removal,
        verify = verify,
    )
}

fn parse_removal_output(output: &str) -> ApiResult<Vec<RawRemoval>> {
    let json = crate::system::extract_json(output)?;
    let value: serde_json::Value = serde_json::from_str(&json).map_err(|error| {
        ApiError::new("parse_error", "Kaldırma sonuçları okunamadı.").with_detail(error.to_string())
    })?;
    let items: Vec<&serde_json::Value> = match &value {
        serde_json::Value::Array(values) => values.iter().collect(),
        serde_json::Value::Object(_) => vec![&value],
        _ => Vec::new(),
    };
    Ok(items
        .into_iter()
        .filter_map(|item| serde_json::from_value(item.clone()).ok())
        .collect())
}

fn validate_targets(
    inventory: &AppxInventory,
    targets: &[AppxRemovalTarget],
    scope: &str,
) -> (Vec<ValidTarget>, Vec<AppxRemovalItem>) {
    let mut valid = Vec::new();
    let mut invalid = Vec::new();

    for target in targets {
        let identifier = if scope == "provisioned" {
            target.package_name.trim()
        } else {
            target.package_full_name.trim()
        };
        let invalid_item = |reason: String| AppxRemovalItem {
            package_full_name: target.package_full_name.clone(),
            package_family_name: target.package_family_name.clone(),
            name: if target.package_name.trim().is_empty() {
                target.package_family_name.clone()
            } else {
                target.package_name.clone()
            },
            success: false,
            verified: false,
            error: reason,
            restore: "not_restorable".to_string(),
        };

        if !valid_identifier(identifier) {
            invalid.push(invalid_item("Geçersiz paket kimliği.".to_string()));
            continue;
        }
        let found = if scope == "provisioned" {
            inventory.packages.iter().find(|package| {
                package.provisioned
                    && (package.package_name.eq_ignore_ascii_case(identifier)
                        || package
                            .package_family_name
                            .eq_ignore_ascii_case(&target.package_family_name))
            })
        } else {
            inventory.packages.iter().find(|package| {
                package
                    .package_full_name
                    .eq_ignore_ascii_case(&target.package_full_name)
            })
        };
        let Some(package) = found else {
            invalid.push(invalid_item("Paket bulunamadı.".to_string()));
            continue;
        };
        if !package.removable {
            invalid.push(invalid_item(if package.protected_reason.is_empty() {
                "Bu paket korunuyor.".to_string()
            } else {
                package.protected_reason.clone()
            }));
            continue;
        }
        let installed = match scope {
            "user" => package.installed_current_user,
            "all_users" => package.installed_all_users,
            "provisioned" => package.provisioned,
            _ => false,
        };
        if !installed {
            invalid.push(invalid_item("Paket bu kapsamda kurulu değil.".to_string()));
            continue;
        }
        valid.push(ValidTarget {
            identifier: if scope == "provisioned" {
                package.package_name.clone()
            } else {
                package.package_full_name.clone()
            },
            package_full_name: package.package_full_name.clone(),
            package_family_name: package.package_family_name.clone(),
            name: package.name.clone(),
            restore: package.restore.clone(),
        });
    }

    (valid, invalid)
}

pub fn remove(
    targets: &[AppxRemovalTarget],
    scope: &str,
    create_restore_point: bool,
) -> ApiResult<AppxRemovalResult> {
    if targets.is_empty() {
        return Err(ApiError::validation("Kaldırılacak en az bir paket seçin."));
    }
    if !matches!(scope, "user" | "all_users" | "provisioned") {
        return Err(ApiError::validation("Geçersiz kaldırma kapsamı."));
    }
    if scope_requires_admin(scope) && !is_admin() {
        return Err(ApiError::admin(
            "Tüm kullanıcılar ve provisioned kaldırma için yönetici izni gerekiyor. Uygulamayı yönetici olarak yeniden başlatın.",
        ));
    }

    let inventory = inventory()?;
    if scope == "all_users" && !inventory.all_users_available {
        return Err(ApiError::admin(
            "Tüm kullanıcılar envanteri için yönetici izni gerekiyor.",
        ));
    }
    if scope == "provisioned" && !inventory.provisioned_available {
        return Err(ApiError::admin(
            "Provisioned paket envanteri için yönetici izni gerekiyor.",
        ));
    }

    let (valid, mut items) = validate_targets(&inventory, targets, scope);
    let mut restore_point_created = false;
    let restore_point_error = String::new();

    if create_restore_point && !valid.is_empty() {
        match crate::history::create_restore_point("WinCore X app removal") {
            Ok(_) => restore_point_created = true,
            Err(error) => {
                return Err(ApiError::new(
                    "restore_point_failed",
                    "Geri yükleme noktası oluşturulamadı; kaldırma işlemi başlatılmadı.",
                )
                .with_detail(error.message))
            }
        }
    }

    if !valid.is_empty() {
        let script = removal_script(&valid, scope);
        let requires_admin = scope != "user";
        let output = run_script(&script, requires_admin, 900).map_err(|error| {
            ApiError::new("removal_failed", "Paket kaldırma işlemi başlatılamadı.")
                .with_detail(error.message)
        })?;
        let raw_results = parse_removal_output(&output)?;
        for target in &valid {
            let raw = raw_results
                .iter()
                .find(|item| item.identifier.eq_ignore_ascii_case(&target.identifier));
            let (success, verified, error) = match raw {
                Some(item) => (item.success, item.verified, item.error.clone()),
                None => (false, false, "Kaldırma sonucu alınamadı.".to_string()),
            };
            let error = if success && !verified {
                if error.is_empty() {
                    "Kaldırma sonrası paket hâlâ mevcut.".to_string()
                } else {
                    error
                }
            } else {
                error
            };
            items.push(AppxRemovalItem {
                package_full_name: target.package_full_name.clone(),
                package_family_name: target.package_family_name.clone(),
                name: target.name.clone(),
                success,
                verified,
                error,
                restore: target.restore.clone(),
            });
        }
    }

    let removed_count = items
        .iter()
        .filter(|item| item.success && item.verified)
        .count();
    let failed_count = items.len().saturating_sub(removed_count);
    Ok(AppxRemovalResult {
        scope: scope.to_string(),
        items,
        restore_point_created,
        restore_point_error,
        removed_count,
        failed_count,
    })
}

pub fn open_store(family_name: &str) -> ApiResult<()> {
    let family = family_name.trim();
    if !valid_identifier(family) {
        return Err(ApiError::validation("Geçersiz paket kimliği."));
    }
    let uri = format!("ms-windows-store://pdp/?PFN={family}");
    open_path(Path::new(&uri), None, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(
        name: &str,
        family: &str,
        full: &str,
        publisher: &str,
        signature: &str,
        framework: bool,
        non_removable: bool,
    ) -> RawPackage {
        RawPackage {
            name: name.to_string(),
            package_name: identity_from_family(family),
            package_full_name: full.to_string(),
            package_family_name: family.to_string(),
            publisher: publisher.to_string(),
            version: "1.0.0.0".to_string(),
            architecture: "x64".to_string(),
            is_framework: framework,
            non_removable,
            signature_kind: signature.to_string(),
            install_location: String::new(),
            is_bundle: false,
            dependencies: Vec::new(),
            users: Vec::new(),
        }
    }

    #[test]
    fn identifier_validation_rejects_injection() {
        assert!(valid_identifier(
            "Microsoft.WindowsCalculator_8wekyb3d8bbwe"
        ));
        assert!(valid_identifier(
            "Microsoft.WindowsCalculator_1.0.0.0_x64__8wekyb3d8bbwe"
        ));
        assert!(!valid_identifier(""));
        assert!(!valid_identifier("bad name"));
        assert!(!valid_identifier("pkg'; Remove-Item C:\\ -Recurse; '"));
        assert!(!valid_identifier("pkg|whoami"));
        assert!(!valid_identifier(&"a".repeat(MAX_IDENTIFIER + 1)));
    }

    #[test]
    fn inventory_merges_scopes_and_classifies() {
        let mut current = vec![
            raw(
                "Calculator",
                "Microsoft.WindowsCalculator_8wekyb3d8bbwe",
                "Microsoft.WindowsCalculator_1.0.0.0_x64__8wekyb3d8bbwe",
                "CN=Microsoft Corporation",
                "Store",
                false,
                false,
            ),
            raw(
                "Dell Support",
                "DellInc.DellSupport_8wekyb3d8bbwe",
                "DellInc.DellSupport_1.0.0.0_x64__8wekyb3d8bbwe",
                "CN=Dell Inc.",
                "Store",
                false,
                false,
            ),
            raw(
                "Shell",
                "Microsoft.Windows.ShellExperienceHost_cw5n1h2txyewy",
                "Microsoft.Windows.ShellExperienceHost_10.0.0.0_neutral_neutral_cw5n1h2txyewy",
                "CN=Microsoft Windows",
                "System",
                false,
                true,
            ),
            raw(
                "Framework",
                "Microsoft.VCLibs.140.00_8wekyb3d8bbwe",
                "Microsoft.VCLibs.140.00_14.0.0.0_x64__8wekyb3d8bbwe",
                "CN=Microsoft Corporation",
                "Store",
                true,
                false,
            ),
        ];
        current[0].dependencies =
            vec!["Microsoft.VCLibs.140.00_14.0.0.0_x64__8wekyb3d8bbwe".to_string()];
        let mut all_users = current.clone();
        for item in &mut all_users {
            item.users = vec!["DOMAIN\\Other".to_string()];
        }
        let provisioned = vec![raw(
            "Provisioned App",
            "Contoso.App_8wekyb3d8bbwe",
            "",
            "8wekyb3d8bbwe",
            "Provisioned",
            false,
            false,
        )];

        let inventory = build_inventory(
            RawInventory {
                current,
                all_users,
                provisioned,
                all_users_ok: true,
                provisioned_ok: true,
                errors: Vec::new(),
            },
            true,
        );

        let calculator = inventory
            .packages
            .iter()
            .find(|p| {
                p.package_family_name
                    .starts_with("Microsoft.WindowsCalculator")
            })
            .expect("calculator");
        assert!(calculator.removable);
        assert_eq!(calculator.category, "optional");
        assert_eq!(calculator.restore, "restore_available");
        assert!(calculator.installed_current_user);
        assert!(calculator.installed_all_users);

        let shell = inventory
            .packages
            .iter()
            .find(|p| {
                p.package_family_name
                    .starts_with("Microsoft.Windows.ShellExperienceHost")
            })
            .expect("shell");
        assert!(!shell.removable);
        assert_eq!(shell.category, "system");

        let framework = inventory
            .packages
            .iter()
            .find(|p| p.package_family_name.starts_with("Microsoft.VCLibs"))
            .expect("framework");
        assert!(!framework.removable);
        assert_eq!(framework.category, "framework");

        let dell = inventory
            .packages
            .iter()
            .find(|p| p.package_family_name.starts_with("DellInc."))
            .expect("dell");
        assert_eq!(dell.category, "oem");
        assert!(dell.removable);
        assert_eq!(dell.restore, "restore_available");

        let provisioned = inventory
            .packages
            .iter()
            .find(|p| p.package_family_name.starts_with("Contoso.App"))
            .expect("provisioned");
        assert!(provisioned.provisioned);
        assert_eq!(provisioned.scope, "provisioned");
    }

    #[test]
    fn protected_identity_is_not_removable() {
        let inventory = build_inventory(
            RawInventory {
                current: vec![raw(
                    "Store",
                    "Microsoft.WindowsStore_8wekyb3d8bbwe",
                    "Microsoft.WindowsStore_1.0.0.0_x64__8wekyb3d8bbwe",
                    "CN=Microsoft Corporation",
                    "Store",
                    false,
                    false,
                )],
                ..Default::default()
            },
            false,
        );
        let store = &inventory.packages[0];
        assert!(!store.removable);
        assert_eq!(store.category, "system");
    }

    #[test]
    fn validate_targets_reports_each_package() {
        let inventory = build_inventory(
            RawInventory {
                current: vec![
                    raw(
                        "Calculator",
                        "Microsoft.WindowsCalculator_8wekyb3d8bbwe",
                        "Microsoft.WindowsCalculator_1.0.0.0_x64__8wekyb3d8bbwe",
                        "CN=Microsoft Corporation",
                        "Store",
                        false,
                        false,
                    ),
                    raw(
                        "Store",
                        "Microsoft.WindowsStore_8wekyb3d8bbwe",
                        "Microsoft.WindowsStore_1.0.0.0_x64__8wekyb3d8bbwe",
                        "CN=Microsoft Corporation",
                        "Store",
                        false,
                        false,
                    ),
                ],
                ..Default::default()
            },
            false,
        );
        let targets = vec![
            AppxRemovalTarget {
                package_full_name: "Microsoft.WindowsCalculator_1.0.0.0_x64__8wekyb3d8bbwe"
                    .to_string(),
                package_family_name: "Microsoft.WindowsCalculator_8wekyb3d8bbwe".to_string(),
                package_name: "Microsoft.WindowsCalculator".to_string(),
            },
            AppxRemovalTarget {
                package_full_name: "Microsoft.WindowsStore_1.0.0.0_x64__8wekyb3d8bbwe".to_string(),
                package_family_name: "Microsoft.WindowsStore_8wekyb3d8bbwe".to_string(),
                package_name: "Microsoft.WindowsStore".to_string(),
            },
            AppxRemovalTarget {
                package_full_name: "Missing.App_1.0.0.0_x64__8wekyb3d8bbwe".to_string(),
                package_family_name: "Missing.App_8wekyb3d8bbwe".to_string(),
                package_name: "Missing.App".to_string(),
            },
            AppxRemovalTarget {
                package_full_name: "bad name".to_string(),
                package_family_name: "bad name".to_string(),
                package_name: "bad name".to_string(),
            },
        ];

        let (valid, invalid) = validate_targets(&inventory, &targets, "user");
        assert_eq!(valid.len(), 1);
        assert_eq!(
            valid[0].identifier,
            "Microsoft.WindowsCalculator_1.0.0.0_x64__8wekyb3d8bbwe"
        );
        assert_eq!(invalid.len(), 3);
        assert!(invalid
            .iter()
            .any(|item| item.error.contains("korunuyor") || item.error.contains("Korunan")));
        assert!(invalid.iter().any(|item| item.error.contains("bulunamadı")));
        assert!(invalid.iter().any(|item| item.error.contains("Geçersiz")));
    }

    #[test]
    fn parse_removal_output_handles_array_and_object() {
        let array = r#"[{"identifier":"A","success":true,"error":"","verified":true},{"identifier":"B","success":false,"error":"fail","verified":false}]"#;
        let parsed = parse_removal_output(array).expect("array");
        assert_eq!(parsed.len(), 2);
        assert!(parsed[0].success && parsed[0].verified);
        assert!(!parsed[1].success);

        let single = r#"{"identifier":"A","success":true,"error":"","verified":true}"#;
        let parsed = parse_removal_output(single).expect("object");
        assert_eq!(parsed.len(), 1);
    }

    #[test]
    fn inventory_json_parse_round_trip() {
        let json = r#"{
            "current": [{
                "name": "Calculator",
                "packageName": "Microsoft.WindowsCalculator",
                "packageFullName": "Microsoft.WindowsCalculator_1.0.0.0_x64__8wekyb3d8bbwe",
                "packageFamilyName": "Microsoft.WindowsCalculator_8wekyb3d8bbwe",
                "publisher": "CN=Microsoft Corporation",
                "version": "1.0.0.0",
                "architecture": "x64",
                "isFramework": false,
                "nonRemovable": false,
                "signatureKind": "Store",
                "installLocation": "",
                "isBundle": false,
                "dependencies": []
            }],
            "allUsers": [],
            "provisioned": [],
            "allUsersOk": false,
            "provisionedOk": false,
            "errors": ["allUsers: access denied"]
        }"#;
        let raw: RawInventory = serde_json::from_str(json).expect("raw inventory");
        let inventory = build_inventory(raw, false);
        assert_eq!(inventory.packages.len(), 1);
        assert!(!inventory.all_users_available);
        assert_eq!(inventory.errors.len(), 1);
    }

    #[test]
    fn invalid_scope_and_unknown_setting_are_rejected() {
        let error = remove(
            &[AppxRemovalTarget {
                package_full_name: "A_1.0.0.0_x64__8wekyb3d8bbwe".to_string(),
                package_family_name: "A_8wekyb3d8bbwe".to_string(),
                package_name: "A".to_string(),
            }],
            "everything",
            false,
        )
        .expect_err("invalid scope");
        assert_eq!(error.code, "invalid_input");
    }

    #[test]
    fn admin_only_scopes_are_flagged() {
        assert!(!scope_requires_admin("user"));
        assert!(!scope_requires_admin("invalid"));
        assert!(scope_requires_admin("all_users"));
        assert!(scope_requires_admin("provisioned"));
    }

    #[test]
    fn translations_cover_appx_keys() {
        let source = include_str!("../../src/lib/i18n.tsx");
        let keys = [
            "apps.tab.packages",
            "apps.tab.updates",
            "apps.reload",
            "apps.inventory.title",
            "apps.inventory.desc",
            "apps.inventory.search",
            "apps.inventory.scanned",
            "apps.inventory.scanFailed",
            "apps.inventory.empty",
            "apps.inventory.emptyDesc",
            "apps.inventory.adminNotice",
            "apps.inventory.adminDesc",
            "apps.inventory.relaunch",
            "apps.inventory.relaunchImpact",
            "apps.inventory.partial",
            "apps.category.all",
            "apps.category.system",
            "apps.category.oem",
            "apps.category.optional",
            "apps.category.framework",
            "apps.category.unknown",
            "apps.scope.user",
            "apps.scope.all_users",
            "apps.scope.provisioned",
            "apps.restore.restore_available",
            "apps.restore.conditional_restore",
            "apps.restore.not_restorable",
            "apps.catalog.otherUsers",
            "apps.preview.title",
            "apps.preview.desc",
            "apps.preview.scope",
            "apps.preview.restorePoint",
            "apps.preview.restorePointHint",
            "apps.preview.restoreUnavailable",
            "apps.remove.selected",
            "apps.remove.selectedDesc",
            "apps.remove.confirmTitle",
            "apps.remove.confirmImpact",
            "apps.remove.criticalAck",
            "apps.remove.done",
            "apps.remove.partial",
            "apps.remove.protected",
            "apps.remove.restoreUnavailable",
            "apps.result.title",
            "apps.result.removed",
            "apps.result.failed",
            "apps.result.notVerified",
            "apps.openStore",
            "apps.storeUnavailable",
        ];
        for key in keys {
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
        // Recovery Stage A: Apps/Privacy/Personalization pages are removed
        // from all profiles; Power Mode is registered for Game/Advanced.
        let profiles = include_str!("../../src/lib/profiles.ts");
        assert!(!profiles.contains("\"apps\""));
        assert!(!profiles.contains("\"privacy\""));
        assert!(!profiles.contains("\"personalization\""));
        assert!(!profiles.contains("\"dns\""));
        assert!(!profiles.contains("\"tools\""));
        assert!(profiles.contains("\"power_mode\""));
        assert!(profiles.contains("export function visiblePagesFor"));

        let onboarding = include_str!("../../src/components/ProfileOnboarding.tsx");
        assert!(!onboarding.contains("const profileModules"));
        assert!(onboarding.contains("visiblePagesFor"));
    }
}

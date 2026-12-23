use serde::{Deserialize, Serialize};

/// Packages that are commonly preinstalled and generally non-essential.
const REMOVABLE_ALLOWLIST: &[&str] = &[
    "Microsoft.BingNews",
    "Microsoft.BingWeather",
    "Microsoft.BingSearch",
    "Microsoft.GetHelp",
    "Microsoft.Getstarted",
    "Microsoft.MicrosoftOfficeHub",
    "Microsoft.MicrosoftSolitaireCollection",
    "Microsoft.People",
    "Microsoft.WindowsFeedbackHub",
    "Microsoft.XboxApp",
    "Microsoft.XboxGamingOverlay",
    "Microsoft.XboxGameOverlay",
    "Microsoft.XboxSpeechToTextOverlay",
    "Microsoft.Xbox.TCUI",
    "Microsoft.GamingApp",
    "Microsoft.YourPhone",
    "Microsoft.ZuneMusic",
    "Microsoft.ZuneVideo",
    "Microsoft.MixedReality.Portal",
    "Microsoft.SkypeApp",
    "Microsoft.Microsoft3DViewer",
    "Microsoft.Print3D",
    "Microsoft.Wallet",
    "Microsoft.Todos",
    "Microsoft.PowerAutomateDesktop",
    "Microsoft.OutlookForWindows",
    "MicrosoftTeams",
    "MSTeams",
    "Clipchamp.Clipchamp",
    "Microsoft.549981C3F5F10",
    "king.com.CandyCrushSaga",
    "king.com.CandyCrushSodaSaga",
    "Disney.37853FC22B2CE",
    "SpotifyAB.SpotifyMusic",
    "Facebook.Facebook",
    "king.com.FarmHeroesSaga",
    "Microsoft.Messaging",
    "Microsoft.OneConnect",
    "Microsoft.MicrosoftStickyNotes",
    "Microsoft.WindowsMaps",
    "Microsoft.WindowsSoundRecorder",
];

/// Core Windows packages that must never be removed.
const PROTECTED_BLOCKLIST: &[&str] = &[
    "Microsoft.WindowsStore",
    "Microsoft.StorePurchaseApp",
    "Microsoft.DesktopAppInstaller",
    "Microsoft.VCLibs",
    "Microsoft.NET.Native",
    "Microsoft.UI.Xaml",
    "Microsoft.WindowsAppRuntime",
    "Microsoft.SecHealthUI",
    "Microsoft.Windows.SecHealthUI",
    "Microsoft.WindowsCalculator",
    "Microsoft.WindowsNotepad",
    "Microsoft.Paint",
    "Microsoft.ScreenSketch",
    "Microsoft.WindowsCamera",
    "Microsoft.WindowsAlarms",
    "Microsoft.MicrosoftEdge",
    "Microsoft.MicrosoftEdge.Stable",
    "Microsoft.Win32WebViewHost",
    "Microsoft.AAD.BrokerPlugin",
    "Microsoft.AccountsControl",
    "Microsoft.BioEnrollment",
    "Microsoft.CredDialogHost",
    "Microsoft.LockApp",
    "Microsoft.Windows.ShellExperienceHost",
    "Microsoft.Windows.StartMenuExperienceHost",
    "Microsoft.Windows.Search",
    "Microsoft.Windows.CloudExperienceHost",
    "Microsoft.Windows.ContentDeliveryManager",
    "windows.immersivecontrolpanel",
    "Microsoft.Windows.Photos",
    "Microsoft.HEIFImageExtension",
    "Microsoft.VP9VideoExtensions",
    "Microsoft.WebMediaExtensions",
    "Microsoft.WebpImageExtension",
    "Microsoft.HEVCVideoExtension",
    "Microsoft.Winget.Source",
    "Microsoft.Services.Store.Engagement",
    "Microsoft.XboxGameCallableUI",
    "Microsoft.XboxIdentityProvider",
    "MicrosoftWindows.Client.CBS",
    "MicrosoftWindows.UndockedDevKit",
    "Microsoft.ApplicationCompatibilityEnhancements",
    "Microsoft.AV1VideoExtension",
    "Microsoft.RawImageExtension",
    "Microsoft.MPEG2VideoExtension",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BloatPackage {
    pub name: String,
    pub package_full_name: String,
    pub version: String,
    pub publisher: String,
    pub removable: bool,
    pub protected: bool,
}

pub fn is_protected(name: &str) -> bool {
    PROTECTED_BLOCKLIST
        .iter()
        .any(|blocked| name.eq_ignore_ascii_case(blocked) || name.starts_with(&format!("{blocked}.")))
        || name.starts_with("Microsoft.VCLibs")
        || name.starts_with("Microsoft.NET.Native")
        || name.starts_with("Microsoft.UI.Xaml")
        || name.starts_with("Microsoft.WindowsAppRuntime")
}

pub fn is_allowlisted(name: &str) -> bool {
    REMOVABLE_ALLOWLIST
        .iter()
        .any(|allowed| name.eq_ignore_ascii_case(allowed))
}

pub fn can_remove(name: &str) -> bool {
    is_allowlisted(name) && !is_protected(name)
}

pub fn list_bloat_packages() -> Result<Vec<BloatPackage>, String> {
    let installed = list_installed_packages()?;
    let mut packages: Vec<BloatPackage> = installed
        .into_iter()
        .filter(|pkg| is_allowlisted(&pkg.name) || is_protected(&pkg.name))
        .map(|mut pkg| {
            pkg.protected = is_protected(&pkg.name);
            pkg.removable = can_remove(&pkg.name);
            pkg
        })
        .filter(|pkg| pkg.removable)
        .collect();
    packages.sort_by_key(|pkg| pkg.name.to_lowercase());
    Ok(packages)
}

pub fn remove_package(package: &BloatPackage) -> Result<(), String> {
    if !can_remove(&package.name) {
        return Err(format!(
            "Refusing to remove '{}': it is not on the safe allowlist or is a protected Windows component.",
            package.name
        ));
    }
    if package.package_full_name.is_empty()
        || package.package_full_name.contains(['&', '|', ';', '\n', '"'])
    {
        return Err("Package identity looks invalid.".into());
    }
    remove_installed_package(&package.package_full_name)
}

fn list_installed_packages() -> Result<Vec<BloatPackage>, String> {
    #[cfg(windows)]
    {
        windows_list_packages()
    }
    #[cfg(not(windows))]
    {
        Ok(mock_packages())
    }
}

fn remove_installed_package(full_name: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        windows_remove_package(full_name)
    }
    #[cfg(not(windows))]
    {
        let _ = full_name;
        Ok(())
    }
}

#[cfg(windows)]
fn windows_list_packages() -> Result<Vec<BloatPackage>, String> {
    let mut cmd = crate::process::hidden_command("powershell");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-WindowStyle",
        "Hidden",
        "-Command",
        "Get-AppxPackage | Select-Object Name,PackageFullName,Version,Publisher | ConvertTo-Json -Compress",
    ]);
    let output = crate::process::output_timeout(&mut cmd, std::time::Duration::from_secs(45))
        .map_err(|e| format!("Could not query Appx packages: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).to_string());
    }
    parse_package_json(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(windows)]
fn windows_remove_package(full_name: &str) -> Result<(), String> {
    let script = format!(
        "Remove-AppxPackage -Package '{}'",
        full_name.replace('\'', "''")
    );
    let mut cmd = crate::process::hidden_command("powershell");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-WindowStyle",
        "Hidden",
        "-Command",
        &script,
    ]);
    let output = crate::process::output_timeout(&mut cmd, std::time::Duration::from_secs(45))
        .map_err(|e| format!("Could not remove Appx package: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).to_string())
    }
}

pub fn parse_package_json(raw: &str) -> Result<Vec<BloatPackage>, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    let value: serde_json::Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let rows = match value {
        serde_json::Value::Array(items) => items,
        other => vec![other],
    };
    let mut packages = Vec::new();
    for row in rows {
        let name = row
            .get("Name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if name.is_empty() {
            continue;
        }
        packages.push(BloatPackage {
            name: name.clone(),
            package_full_name: row
                .get("PackageFullName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            version: row
                .get("Version")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            publisher: row
                .get("Publisher")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            removable: can_remove(&name),
            protected: is_protected(&name),
        });
    }
    Ok(packages)
}

#[cfg(not(windows))]
fn mock_packages() -> Vec<BloatPackage> {
    [
        (
            "Microsoft.BingWeather",
            "Microsoft.BingWeather_4.53.0.0_x64__8wekyb3d8bbwe",
        ),
        (
            "Microsoft.WindowsStore",
            "Microsoft.WindowsStore_22404.0.0.0_x64__8wekyb3d8bbwe",
        ),
        (
            "king.com.CandyCrushSaga",
            "king.com.CandyCrushSaga_1.0.0.0_x64__kgqvnymyfvs32",
        ),
    ]
    .into_iter()
    .map(|(name, full)| BloatPackage {
        name: name.into(),
        package_full_name: full.into(),
        version: "1.0.0.0".into(),
        publisher: "CN=Mock".into(),
        removable: can_remove(name),
        protected: is_protected(name),
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_and_shell_are_protected() {
        assert!(is_protected("Microsoft.WindowsStore"));
        assert!(is_protected("Microsoft.Windows.ShellExperienceHost"));
        assert!(is_protected("Microsoft.VCLibs.140.00"));
        assert!(!can_remove("Microsoft.WindowsStore"));
        assert!(!can_remove("Microsoft.DesktopAppInstaller"));
    }

    #[test]
    fn allowlisted_bloat_can_be_removed() {
        assert!(can_remove("Microsoft.BingWeather"));
        assert!(can_remove("king.com.CandyCrushSaga"));
        assert!(!can_remove("Microsoft.WindowsCalculator"));
        assert!(!can_remove("SomeRandom.Package"));
    }

    #[test]
    fn remove_refuses_protected_packages() {
        let pkg = BloatPackage {
            name: "Microsoft.WindowsStore".into(),
            package_full_name: "Microsoft.WindowsStore_1.0.0.0_x64__8wekyb3d8bbwe".into(),
            version: "1.0".into(),
            publisher: "CN=Microsoft".into(),
            removable: false,
            protected: true,
        };
        let err = remove_package(&pkg).unwrap_err();
        assert!(err.contains("Refusing to remove"));
    }

    #[test]
    fn parses_single_and_array_json() {
        let single = r#"{"Name":"Microsoft.BingWeather","PackageFullName":"Microsoft.BingWeather_1","Version":"1","Publisher":"CN=Microsoft"}"#;
        let parsed = parse_package_json(single).unwrap();
        assert_eq!(parsed.len(), 1);
        assert!(parsed[0].removable);

        let array = r#"[{"Name":"Microsoft.WindowsStore","PackageFullName":"store","Version":"1","Publisher":"CN=Microsoft"}]"#;
        let parsed = parse_package_json(array).unwrap();
        assert!(parsed[0].protected);
        assert!(!parsed[0].removable);
    }
}

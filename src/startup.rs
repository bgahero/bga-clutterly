use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::paths::{self, ScanEnv};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartupHive {
    CurrentUser,
    LocalMachine,
    UserFolder,
    CommonFolder,
}

impl StartupHive {
    pub fn label(self) -> &'static str {
        match self {
            StartupHive::CurrentUser => "HKCU Run",
            StartupHive::LocalMachine => "HKLM Run",
            StartupHive::UserFolder => "User Startup folder",
            StartupHive::CommonFolder => "Common Startup folder",
        }
    }

    pub fn requires_admin(self) -> bool {
        matches!(self, StartupHive::LocalMachine | StartupHive::CommonFolder)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartupItem {
    pub id: String,
    pub name: String,
    pub command: String,
    pub hive: StartupHive,
    pub enabled: bool,
    pub requires_admin: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct DisabledStore {
    items: Vec<DisabledRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DisabledRecord {
    id: String,
    name: String,
    command: String,
    hive: StartupHive,
    original_path: Option<PathBuf>,
}

pub fn list_startup_items(env: &ScanEnv) -> Vec<StartupItem> {
    let mut items = Vec::new();
    items.extend(list_registry_items(env));
    items.extend(list_folder_items(env));
    items.extend(list_disabled_items());
    items.sort_by_key(|item| item.name.to_lowercase());
    items.dedup_by(|a, b| a.id == b.id);
    items
}

pub fn set_startup_enabled(env: &ScanEnv, item: &StartupItem, enabled: bool) -> Result<(), String> {
    if item.requires_admin && !env.is_elevated && cfg!(windows) {
        return Err(format!(
            "'{}' is a machine-wide startup item and needs administrator rights.",
            item.name
        ));
    }
    if enabled {
        enable_item(env, item)
    } else {
        disable_item(env, item)
    }
}

fn disabled_store_path() -> PathBuf {
    paths::data_dir().join("disabled-startup.json")
}

fn load_disabled() -> DisabledStore {
    fs::read_to_string(disabled_store_path())
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save_disabled(store: &DisabledStore) -> Result<(), String> {
    let path = disabled_store_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(
        path,
        serde_json::to_string_pretty(store).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

fn list_disabled_items() -> Vec<StartupItem> {
    load_disabled()
        .items
        .into_iter()
        .map(|record| StartupItem {
            id: record.id,
            name: record.name,
            command: record.command,
            hive: record.hive,
            enabled: false,
            requires_admin: record.hive.requires_admin(),
        })
        .collect()
}

fn disable_item(env: &ScanEnv, item: &StartupItem) -> Result<(), String> {
    match item.hive {
        StartupHive::CurrentUser | StartupHive::LocalMachine => {
            disable_registry(item)?;
        }
        StartupHive::UserFolder | StartupHive::CommonFolder => {
            disable_folder(env, item)?;
        }
    }
    let mut store = load_disabled();
    store.items.retain(|r| r.id != item.id);
    store.items.push(DisabledRecord {
        id: item.id.clone(),
        name: item.name.clone(),
        command: item.command.clone(),
        hive: item.hive,
        original_path: folder_path_for(env, item),
    });
    save_disabled(&store)
}

fn enable_item(env: &ScanEnv, item: &StartupItem) -> Result<(), String> {
    let mut store = load_disabled();
    let record = store
        .items
        .iter()
        .find(|r| r.id == item.id)
        .cloned()
        .ok_or_else(|| format!("No saved state for '{}'.", item.name))?;
    match record.hive {
        StartupHive::CurrentUser | StartupHive::LocalMachine => enable_registry(&record)?,
        StartupHive::UserFolder | StartupHive::CommonFolder => enable_folder(env, &record)?,
    }
    store.items.retain(|r| r.id != item.id);
    save_disabled(&store)
}

fn folder_path_for(env: &ScanEnv, item: &StartupItem) -> Option<PathBuf> {
    match item.hive {
        StartupHive::UserFolder => Some(user_startup_dir(env).join(&item.name)),
        StartupHive::CommonFolder => Some(common_startup_dir(env).join(&item.name)),
        _ => None,
    }
}

fn user_startup_dir(env: &ScanEnv) -> PathBuf {
    env.app_data
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join("Startup")
}

fn common_startup_dir(env: &ScanEnv) -> PathBuf {
    env.program_data
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join("StartUp")
}

fn disabled_folder() -> PathBuf {
    paths::data_dir().join("disabled-startup-files")
}

fn list_folder_items(env: &ScanEnv) -> Vec<StartupItem> {
    let mut items = Vec::new();
    items.extend(read_startup_folder(
        &user_startup_dir(env),
        StartupHive::UserFolder,
    ));
    items.extend(read_startup_folder(
        &common_startup_dir(env),
        StartupHive::CommonFolder,
    ));
    items
}

fn read_startup_folder(dir: &Path, hive: StartupHive) -> Vec<StartupItem> {
    let mut items = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return items;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.eq_ignore_ascii_case("desktop.ini") {
            continue;
        }
        items.push(StartupItem {
            id: format!("{:?}:{name}", hive),
            name: name.clone(),
            command: path.display().to_string(),
            hive,
            enabled: true,
            requires_admin: hive.requires_admin(),
        });
    }
    items
}

fn disable_folder(_env: &ScanEnv, item: &StartupItem) -> Result<(), String> {
    let source = PathBuf::from(&item.command);
    if !source.exists() {
        return Err(format!("Startup file '{}' was not found.", item.command));
    }
    let dest_dir = disabled_folder();
    fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;
    let dest = dest_dir.join(&item.name);
    fs::rename(&source, &dest).map_err(|e| e.to_string())?;
    Ok(())
}

fn enable_folder(env: &ScanEnv, record: &DisabledRecord) -> Result<(), String> {
    let source = disabled_folder().join(&record.name);
    let dest = record
        .original_path
        .clone()
        .or_else(|| folder_path_for(env, &StartupItem {
            id: record.id.clone(),
            name: record.name.clone(),
            command: record.command.clone(),
            hive: record.hive,
            enabled: false,
            requires_admin: record.hive.requires_admin(),
        }))
        .ok_or_else(|| "Missing original startup path.".to_string())?;
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::rename(&source, &dest).map_err(|e| e.to_string())?;
    Ok(())
}

fn list_registry_items(_env: &ScanEnv) -> Vec<StartupItem> {
    #[cfg(windows)]
    {
        let mut items = Vec::new();
        items.extend(read_run_key(
            winreg::enums::HKEY_CURRENT_USER,
            StartupHive::CurrentUser,
        ));
        items.extend(read_run_key(
            winreg::enums::HKEY_LOCAL_MACHINE,
            StartupHive::LocalMachine,
        ));
        items
    }
    #[cfg(not(windows))]
    {
        mock_registry_items()
    }
}

#[cfg(windows)]
fn read_run_key(hive: winreg::HKEY, kind: StartupHive) -> Vec<StartupItem> {
    use winreg::RegKey;
    let root = RegKey::predef(hive);
    let Ok(key) = root.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run") else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for value in key.enum_values().flatten() {
        let (name, data) = value;
        items.push(StartupItem {
            id: format!("{:?}:{name}", kind),
            name: name.clone(),
            command: data.to_string(),
            hive: kind,
            enabled: true,
            requires_admin: kind.requires_admin(),
        });
    }
    items
}

#[cfg(windows)]
fn disable_registry(item: &StartupItem) -> Result<(), String> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_ALL_ACCESS};
    use winreg::RegKey;
    let hive = match item.hive {
        StartupHive::CurrentUser => HKEY_CURRENT_USER,
        StartupHive::LocalMachine => HKEY_LOCAL_MACHINE,
        _ => return Err("Not a registry startup item.".into()),
    };
    let root = RegKey::predef(hive);
    let key = root
        .open_subkey_with_flags(
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            KEY_ALL_ACCESS,
        )
        .map_err(|e| e.to_string())?;
    key.delete_value(&item.name).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(windows)]
fn enable_registry(record: &DisabledRecord) -> Result<(), String> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_ALL_ACCESS};
    use winreg::RegKey;
    let hive = match record.hive {
        StartupHive::CurrentUser => HKEY_CURRENT_USER,
        StartupHive::LocalMachine => HKEY_LOCAL_MACHINE,
        _ => return Err("Not a registry startup item.".into()),
    };
    let root = RegKey::predef(hive);
    let (key, _) = root
        .create_subkey_with_flags(
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            KEY_ALL_ACCESS,
        )
        .map_err(|e| e.to_string())?;
    key.set_value(&record.name, &record.command)
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(not(windows))]
fn disable_registry(item: &StartupItem) -> Result<(), String> {
    mock_registry_remove(&item.name, item.hive)
}

#[cfg(not(windows))]
fn enable_registry(record: &DisabledRecord) -> Result<(), String> {
    mock_registry_add(&record.name, &record.command, record.hive)
}

#[cfg(not(windows))]
fn mock_registry_path() -> PathBuf {
    paths::data_dir().join("mock-run-keys.json")
}

#[cfg(not(windows))]
fn mock_registry_items() -> Vec<StartupItem> {
    #[derive(Serialize, Deserialize, Default)]
    struct MockKeys {
        hkcu: Vec<(String, String)>,
        hklm: Vec<(String, String)>,
    }
    let store: MockKeys = fs::read_to_string(mock_registry_path())
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    let mut items = Vec::new();
    for (name, command) in store.hkcu {
        items.push(StartupItem {
            id: format!("{:?}:{name}", StartupHive::CurrentUser),
            name,
            command,
            hive: StartupHive::CurrentUser,
            enabled: true,
            requires_admin: false,
        });
    }
    for (name, command) in store.hklm {
        items.push(StartupItem {
            id: format!("{:?}:{name}", StartupHive::LocalMachine),
            name,
            command,
            hive: StartupHive::LocalMachine,
            enabled: true,
            requires_admin: true,
        });
    }
    items
}

#[cfg(not(windows))]
fn mock_registry_remove(name: &str, hive: StartupHive) -> Result<(), String> {
    #[derive(Serialize, Deserialize, Default)]
    struct MockKeys {
        hkcu: Vec<(String, String)>,
        hklm: Vec<(String, String)>,
    }
    let path = mock_registry_path();
    let mut store: MockKeys = fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    match hive {
        StartupHive::CurrentUser => store.hkcu.retain(|(n, _)| n != name),
        StartupHive::LocalMachine => store.hklm.retain(|(n, _)| n != name),
        _ => {}
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(path, serde_json::to_string_pretty(&store).unwrap()).map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn mock_registry_add(name: &str, command: &str, hive: StartupHive) -> Result<(), String> {
    #[derive(Serialize, Deserialize, Default)]
    struct MockKeys {
        hkcu: Vec<(String, String)>,
        hklm: Vec<(String, String)>,
    }
    let path = mock_registry_path();
    let mut store: MockKeys = fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    match hive {
        StartupHive::CurrentUser => store.hkcu.push((name.to_string(), command.to_string())),
        StartupHive::LocalMachine => store.hklm.push((name.to_string(), command.to_string())),
        _ => {}
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(path, serde_json::to_string_pretty(&store).unwrap()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn folder_startup_toggle_is_reversible() {
        let dir = tempdir().unwrap();
        std::env::set_var("BGA_CLUTTERLY_DATA_DIR", dir.path().join("data"));
        let env = ScanEnv::for_test(dir.path());
        let startup = user_startup_dir(&env);
        fs::create_dir_all(&startup).unwrap();
        fs::write(startup.join("Notes.lnk"), b"shortcut").unwrap();

        let items = list_startup_items(&env);
        let item = items
            .iter()
            .find(|i| i.name == "Notes.lnk")
            .cloned()
            .expect("startup item");
        assert!(item.enabled);
        set_startup_enabled(&env, &item, false).unwrap();
        assert!(!startup.join("Notes.lnk").exists());

        let disabled = list_startup_items(&env)
            .into_iter()
            .find(|i| i.name == "Notes.lnk")
            .unwrap();
        assert!(!disabled.enabled);
        set_startup_enabled(&env, &disabled, true).unwrap();
        assert!(startup.join("Notes.lnk").exists());
    }
}

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::paths::ScanEnv;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CategoryId {
    #[default]
    UserTemp,
    WindowsTemp,
    RecycleBin,
    ThumbnailCache,
    ErrorReports,
    DeliveryOptimization,
    WindowsUpdateCache,
    OldWindowsLogs,
    BrowserCache,
    DiscordCache,
    ShaderCache,
    NpmCache,
    PipCache,
    CargoCache,
}

impl CategoryId {
    pub fn all() -> &'static [CategoryId] {
        &[
            CategoryId::UserTemp,
            CategoryId::WindowsTemp,
            CategoryId::RecycleBin,
            CategoryId::ThumbnailCache,
            CategoryId::ErrorReports,
            CategoryId::DeliveryOptimization,
            CategoryId::WindowsUpdateCache,
            CategoryId::OldWindowsLogs,
            CategoryId::BrowserCache,
            CategoryId::DiscordCache,
            CategoryId::ShaderCache,
            CategoryId::NpmCache,
            CategoryId::PipCache,
            CategoryId::CargoCache,
        ]
    }

    pub fn as_str(self) -> &'static str {
        match self {
            CategoryId::UserTemp => "user_temp",
            CategoryId::WindowsTemp => "windows_temp",
            CategoryId::RecycleBin => "recycle_bin",
            CategoryId::ThumbnailCache => "thumbnail_cache",
            CategoryId::ErrorReports => "error_reports",
            CategoryId::DeliveryOptimization => "delivery_optimization",
            CategoryId::WindowsUpdateCache => "windows_update_cache",
            CategoryId::OldWindowsLogs => "old_windows_logs",
            CategoryId::BrowserCache => "browser_cache",
            CategoryId::DiscordCache => "discord_cache",
            CategoryId::ShaderCache => "shader_cache",
            CategoryId::NpmCache => "npm_cache",
            CategoryId::PipCache => "pip_cache",
            CategoryId::CargoCache => "cargo_cache",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::all().iter().copied().find(|id| id.as_str() == value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileMatch {
    Any,
    ThumbnailOrIconCache,
    OlderThanDays(u64),
}

#[derive(Debug, Clone)]
pub struct CategorySpec {
    pub id: CategoryId,
    pub name: &'static str,
    pub description: &'static str,
    pub requires_admin: bool,
    pub default_enabled: bool,
    pub optional: bool,
    pub match_kind: FileMatch,
}

pub fn catalog() -> Vec<CategorySpec> {
    vec![
        CategorySpec {
            id: CategoryId::UserTemp,
            name: "User Temp",
            description: "Temporary files in your user TEMP folder.",
            requires_admin: false,
            default_enabled: true,
            optional: false,
            match_kind: FileMatch::Any,
        },
        CategorySpec {
            id: CategoryId::WindowsTemp,
            name: "Windows Temp",
            description: "System temporary files in C:\\Windows\\Temp.",
            requires_admin: true,
            default_enabled: true,
            optional: false,
            match_kind: FileMatch::Any,
        },
        CategorySpec {
            id: CategoryId::RecycleBin,
            name: "Recycle Bin",
            description: "Files already sent to the Recycle Bin.",
            requires_admin: false,
            default_enabled: true,
            optional: false,
            match_kind: FileMatch::Any,
        },
        CategorySpec {
            id: CategoryId::ThumbnailCache,
            name: "Thumbnail & icon cache",
            description: "Explorer thumbnail and icon cache databases.",
            requires_admin: false,
            default_enabled: true,
            optional: false,
            match_kind: FileMatch::ThumbnailOrIconCache,
        },
        CategorySpec {
            id: CategoryId::ErrorReports,
            name: "Error reports & crash dumps",
            description: "Windows Error Reporting files and application crash dumps.",
            requires_admin: false,
            default_enabled: true,
            optional: false,
            match_kind: FileMatch::Any,
        },
        CategorySpec {
            id: CategoryId::DeliveryOptimization,
            name: "Delivery Optimization",
            description: "Peer-to-peer Windows update download cache.",
            requires_admin: true,
            default_enabled: true,
            optional: false,
            match_kind: FileMatch::Any,
        },
        CategorySpec {
            id: CategoryId::WindowsUpdateCache,
            name: "Windows Update cache",
            description: "Downloaded Windows Update packages.",
            requires_admin: true,
            default_enabled: true,
            optional: false,
            match_kind: FileMatch::Any,
        },
        CategorySpec {
            id: CategoryId::OldWindowsLogs,
            name: "Old Windows logs",
            description: "Windows log files older than the configured age.",
            requires_admin: true,
            default_enabled: true,
            optional: false,
            match_kind: FileMatch::OlderThanDays(7),
        },
        CategorySpec {
            id: CategoryId::BrowserCache,
            name: "Browser caches",
            description: "Chrome, Edge, Brave, Firefox, and Opera cache folders only.",
            requires_admin: false,
            default_enabled: true,
            optional: false,
            match_kind: FileMatch::Any,
        },
        CategorySpec {
            id: CategoryId::DiscordCache,
            name: "Discord cache",
            description: "Discord Cache, Code Cache, and GPUCache folders.",
            requires_admin: false,
            default_enabled: false,
            optional: true,
            match_kind: FileMatch::Any,
        },
        CategorySpec {
            id: CategoryId::ShaderCache,
            name: "Steam & GPU shader caches",
            description: "Steam shader cache and GPU driver shader caches.",
            requires_admin: false,
            default_enabled: false,
            optional: true,
            match_kind: FileMatch::Any,
        },
        CategorySpec {
            id: CategoryId::NpmCache,
            name: "npm cache",
            description: "npm package download cache.",
            requires_admin: false,
            default_enabled: false,
            optional: true,
            match_kind: FileMatch::Any,
        },
        CategorySpec {
            id: CategoryId::PipCache,
            name: "pip cache",
            description: "pip wheel and HTTP caches.",
            requires_admin: false,
            default_enabled: false,
            optional: true,
            match_kind: FileMatch::Any,
        },
        CategorySpec {
            id: CategoryId::CargoCache,
            name: "Cargo cache",
            description: "Downloaded crate archives in the Cargo registry cache.",
            requires_admin: false,
            default_enabled: false,
            optional: true,
            match_kind: FileMatch::Any,
        },
    ]
}

pub fn spec(id: CategoryId) -> CategorySpec {
    catalog()
        .into_iter()
        .find(|c| c.id == id)
        .expect("category catalog is complete")
}

pub fn default_enabled_ids() -> Vec<CategoryId> {
    catalog()
        .into_iter()
        .filter(|c| c.default_enabled)
        .map(|c| c.id)
        .collect()
}

/// Roots that may be walked for a category. Missing directories are omitted.
pub fn roots_for(id: CategoryId, env: &ScanEnv) -> Vec<PathBuf> {
    let mut roots = match id {
        CategoryId::UserTemp => vec![env.user_temp.clone()],
        CategoryId::WindowsTemp => vec![env.windows_temp.clone()],
        CategoryId::RecycleBin => env
            .recycle_bin_mock
            .clone()
            .into_iter()
            .collect::<Vec<_>>(),
        CategoryId::ThumbnailCache => vec![env
            .local_app_data
            .join("Microsoft")
            .join("Windows")
            .join("Explorer")],
        CategoryId::ErrorReports => vec![
            env.local_app_data
                .join("Microsoft")
                .join("Windows")
                .join("WER"),
            env.program_data
                .join("Microsoft")
                .join("Windows")
                .join("WER"),
            env.local_app_data.join("CrashDumps"),
            env.windows_dir.join("Minidump"),
            env.windows_dir.join("LiveKernelReports"),
        ],
        CategoryId::DeliveryOptimization => vec![
            env.windows_dir
                .join("SoftwareDistribution")
                .join("DeliveryOptimization"),
            env.windows_dir
                .join("ServiceProfiles")
                .join("NetworkService")
                .join("AppData")
                .join("Local")
                .join("Microsoft")
                .join("Windows")
                .join("DeliveryOptimization"),
            env.windows_dir
                .join("SoftwareDistribution")
                .join("DeliveryOptimization")
                .join("Cache"),
        ],
        CategoryId::WindowsUpdateCache => {
            vec![env.windows_dir.join("SoftwareDistribution").join("Download")]
        }
        CategoryId::OldWindowsLogs => vec![
            env.windows_dir.join("Logs"),
            env.windows_dir
                .join("SoftwareDistribution")
                .join("DataStore")
                .join("Logs"),
        ],
        CategoryId::BrowserCache => browser_cache_roots(env),
        CategoryId::DiscordCache => chromium_named_caches(&env.app_data.join("discord")),
        CategoryId::ShaderCache => shader_cache_roots(env),
        CategoryId::NpmCache => vec![
            env.local_app_data.join("npm-cache"),
            env.app_data.join("npm-cache"),
        ],
        CategoryId::PipCache => vec![env.local_app_data.join("pip").join("Cache")],
        CategoryId::CargoCache => vec![env.user_profile.join(".cargo").join("registry").join("cache")],
    };
    roots.retain(|p| p.exists());
    roots.sort();
    roots.dedup();
    roots
}

fn browser_cache_roots(env: &ScanEnv) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let chromium = [
        env.local_app_data.join("Google").join("Chrome").join("User Data"),
        env.local_app_data
            .join("Microsoft")
            .join("Edge")
            .join("User Data"),
        env.local_app_data
            .join("BraveSoftware")
            .join("Brave-Browser")
            .join("User Data"),
        env.app_data.join("Opera Software").join("Opera Stable"),
        env.app_data
            .join("Opera Software")
            .join("Opera GX Stable"),
        env.local_app_data
            .join("Opera Software")
            .join("Opera Stable"),
    ];
    for user_data in chromium {
        roots.extend(chromium_profile_caches(&user_data));
        roots.extend(chromium_named_caches(&user_data));
    }
    let firefox_profiles = env
        .local_app_data
        .join("Mozilla")
        .join("Firefox")
        .join("Profiles");
    if firefox_profiles.is_dir() {
        if let Ok(entries) = fs::read_dir(&firefox_profiles) {
            for entry in entries.flatten() {
                let profile = entry.path();
                for name in ["cache2", "startupCache", "OfflineCache", "shader-cache"] {
                    let candidate = profile.join(name);
                    if candidate.exists() {
                        roots.push(candidate);
                    }
                }
            }
        }
    }
    roots
}

fn chromium_profile_caches(user_data: &Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if !user_data.is_dir() {
        return roots;
    }
    let Ok(entries) = fs::read_dir(user_data) else {
        return roots;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let is_profile = name == "Default"
            || name.starts_with("Profile ")
            || name == "Guest Profile"
            || name == "System Profile";
        // Opera stores the profile at the User Data root.
        let looks_like_profile = path.join("Cache").exists()
            || path.join("Code Cache").exists()
            || path.join("GPUCache").exists();
        if is_profile || looks_like_profile {
            roots.extend(chromium_named_caches(&path));
        }
    }
    roots
}

fn chromium_named_caches(root: &Path) -> Vec<PathBuf> {
    ["Cache", "Code Cache", "GPUCache", "ShaderCache", "GrShaderCache"]
        .into_iter()
        .map(|name| root.join(name))
        .filter(|p| p.exists())
        .collect()
}

fn shader_cache_roots(env: &ScanEnv) -> Vec<PathBuf> {
    vec![
        env.program_files_x86
            .join("Steam")
            .join("steamapps")
            .join("shadercache"),
        env.program_files
            .join("Steam")
            .join("steamapps")
            .join("shadercache"),
        env.local_app_data.join("NVIDIA").join("DXCache"),
        env.local_app_data.join("NVIDIA").join("GLCache"),
        env.local_app_data.join("AMD").join("DxCache"),
        env.local_app_data.join("AMD").join("DxcCache"),
        env.local_app_data.join("D3DSCache"),
        env.local_app_data.join("Intel").join("ShaderCache"),
    ]
}

pub fn file_matches(path: &Path, kind: FileMatch, log_max_age_days: u64) -> bool {
    match kind {
        FileMatch::Any => true,
        FileMatch::ThumbnailOrIconCache => path
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| {
                let lower = n.to_ascii_lowercase();
                (lower.starts_with("thumbcache_") || lower.starts_with("iconcache_"))
                    && lower.ends_with(".db")
            })
            .unwrap_or(false),
        FileMatch::OlderThanDays(default_days) => {
            let days = if log_max_age_days == 0 {
                default_days
            } else {
                log_max_age_days
            };
            file_older_than_days(path, days)
        }
    }
}

fn file_older_than_days(path: &Path, days: u64) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    let Ok(modified) = meta.modified() else {
        return false;
    };
    let Ok(age) = modified.elapsed() else {
        return false;
    };
    age.as_secs() >= days.saturating_mul(24 * 60 * 60)
}

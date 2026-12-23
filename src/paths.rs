use std::env;
use std::path::{Path, PathBuf};

/// Resolved locations used by scanning and cleaning.
///
/// Tests construct this against a temporary tree. Production uses real
/// Windows folders (or Linux equivalents so the UI can be exercised off-Windows).
#[derive(Debug, Clone)]
pub struct ScanEnv {
    pub user_temp: PathBuf,
    pub windows_temp: PathBuf,
    pub local_app_data: PathBuf,
    pub app_data: PathBuf,
    pub windows_dir: PathBuf,
    pub program_data: PathBuf,
    pub user_profile: PathBuf,
    pub program_files: PathBuf,
    pub program_files_x86: PathBuf,
    pub data_dir: PathBuf,
    pub recycle_bin_mock: Option<PathBuf>,
    pub is_elevated: bool,
}

impl ScanEnv {
    pub fn detect() -> Self {
        let data_dir = data_dir();
        #[cfg(windows)]
        {
            let user_profile = env_path("USERPROFILE").unwrap_or_else(|| PathBuf::from(r"C:\Users\Default"));
            let local_app_data = env_path("LOCALAPPDATA")
                .unwrap_or_else(|| user_profile.join("AppData").join("Local"));
            let app_data =
                env_path("APPDATA").unwrap_or_else(|| user_profile.join("AppData").join("Roaming"));
            let windows_dir = env_path("WINDIR").unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
            let program_data = env_path("PROGRAMDATA").unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
            let user_temp = env_path("TEMP")
                .or_else(|| env_path("TMP"))
                .unwrap_or_else(|| local_app_data.join("Temp"));
            Self {
                user_temp,
                windows_temp: windows_dir.join("Temp"),
                local_app_data,
                app_data,
                windows_dir,
                program_data,
                user_profile,
                program_files: env_path("ProgramFiles").unwrap_or_else(|| PathBuf::from(r"C:\Program Files")),
                program_files_x86: env_path("ProgramFiles(x86)")
                    .unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)")),
                data_dir,
                recycle_bin_mock: None,
                is_elevated: crate::elevate::is_elevated(),
            }
        }
        #[cfg(not(windows))]
        {
            let home = env_path("HOME").unwrap_or_else(|| PathBuf::from("/tmp"));
            let local_app_data = home.join(".cache");
            let app_data = home.join(".config");
            Self {
                user_temp: env::temp_dir(),
                windows_temp: PathBuf::from("/tmp"),
                local_app_data: local_app_data.clone(),
                app_data: app_data.clone(),
                windows_dir: PathBuf::from("/tmp/bga-clutterly-windows"),
                program_data: PathBuf::from("/tmp/bga-clutterly-programdata"),
                user_profile: home,
                program_files: PathBuf::from("/usr"),
                program_files_x86: PathBuf::from("/usr"),
                data_dir,
                recycle_bin_mock: None,
                is_elevated: false,
            }
        }
    }

    /// Build an environment rooted at `root` for tests and dry fixtures.
    pub fn for_test(root: &Path) -> Self {
        let user_profile = root.join("Users").join("TestUser");
        let local_app_data = user_profile.join("AppData").join("Local");
        let app_data = user_profile.join("AppData").join("Roaming");
        let windows_dir = root.join("Windows");
        Self {
            user_temp: local_app_data.join("Temp"),
            windows_temp: windows_dir.join("Temp"),
            local_app_data,
            app_data,
            windows_dir,
            program_data: root.join("ProgramData"),
            user_profile,
            program_files: root.join("Program Files"),
            program_files_x86: root.join("Program Files (x86)"),
            data_dir: root.join("AppData").join("BGA-Clutterly"),
            recycle_bin_mock: Some(root.join("RecycleBin")),
            is_elevated: false,
        }
    }

    pub fn documents_dir(&self) -> PathBuf {
        self.user_profile.join("Documents")
    }

    pub fn desktop_dir(&self) -> PathBuf {
        self.user_profile.join("Desktop")
    }

    pub fn pictures_dir(&self) -> PathBuf {
        self.user_profile.join("Pictures")
    }

    pub fn videos_dir(&self) -> PathBuf {
        self.user_profile.join("Videos")
    }

    pub fn music_dir(&self) -> PathBuf {
        self.user_profile.join("Music")
    }

    pub fn downloads_dir(&self) -> PathBuf {
        self.user_profile.join("Downloads")
    }
}

pub fn data_dir() -> PathBuf {
    if let Some(override_dir) = env::var_os("BGA_CLUTTERLY_DATA_DIR") {
        return PathBuf::from(override_dir);
    }
    #[cfg(windows)]
    {
        if let Some(appdata) = env_path("APPDATA") {
            return appdata.join("BGA-Clutterly");
        }
    }
    dirs::data_dir()
        .unwrap_or_else(env::temp_dir)
        .join("BGA-Clutterly")
}

fn env_path(key: &str) -> Option<PathBuf> {
    env::var_os(key).map(PathBuf::from).filter(|p| !p.as_os_str().is_empty())
}

/// Normalize a path for prefix comparisons without requiring the path to exist.
pub fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub fn starts_with_ignore_case(path: &Path, prefix: &Path) -> bool {
    let path = normalize(path);
    let prefix = normalize(prefix);
    let path_s = path.to_string_lossy();
    let prefix_s = prefix.to_string_lossy();
    let path_l = path_s.to_lowercase();
    let prefix_l = prefix_s.to_lowercase();
    if path_l == prefix_l {
        return true;
    }
    let sep = std::path::MAIN_SEPARATOR;
    let with_sep = if prefix_l.ends_with(sep) {
        prefix_l.clone()
    } else {
        format!("{prefix_l}{sep}")
    };
    path_l.starts_with(&with_sep) || path_l.starts_with(&format!("{prefix_l}/"))
}

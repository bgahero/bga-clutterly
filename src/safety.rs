use std::fs;
use std::path::{Path, PathBuf};

use crate::paths::{normalize, starts_with_ignore_case, ScanEnv};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SafetyError {
    #[error("refusing to delete '{0}': path is outside allowed cleanup roots")]
    OutsideAllowedRoot(String),
    #[error("refusing to delete '{0}': path is a protected user or system location")]
    ProtectedPath(String),
    #[error("refusing to delete '{0}': cleanup never removes an allowed root itself")]
    RootItself(String),
    #[error("refusing to delete '{0}': path contains a parent-directory segment")]
    ParentSegment(String),
    #[error("refusing to delete '{0}': browser profile data is never cleaned")]
    BrowserProfileData(String),
    #[error("refusing to delete '{0}': symbolic link or junction escapes the allowed root")]
    EscapingLink(String),
}

#[derive(Debug, Clone)]
pub struct SafetyPolicy {
    pub allowed_roots: Vec<PathBuf>,
    pub user_content_prefixes: Vec<PathBuf>,
    pub critical_system_prefixes: Vec<PathBuf>,
}

const BROWSER_FORBIDDEN_NAMES: &[&str] = &[
    "cookies",
    "cookies-journal",
    "login data",
    "login data-journal",
    "logins.json",
    "key4.db",
    "key3.db",
    "bookmarks",
    "bookmarks.bak",
    "history",
    "history-journal",
    "places.sqlite",
    "web data",
    "web data-journal",
    "preferences",
    "secure preferences",
    "favicons",
    "top sites",
    "shortcuts",
    "network action predictor",
];

impl SafetyPolicy {
    pub fn from_env(env: &ScanEnv, allowed_roots: Vec<PathBuf>) -> Self {
        Self {
            allowed_roots,
            user_content_prefixes: vec![
                env.documents_dir(),
                env.desktop_dir(),
                env.pictures_dir(),
                env.videos_dir(),
                env.music_dir(),
                env.downloads_dir(),
                env.user_profile.join("OneDrive"),
            ],
            critical_system_prefixes: vec![
                env.windows_dir.join("System32"),
                env.windows_dir.join("SysWOW64"),
                env.windows_dir.join("WinSxS"),
                env.windows_dir.join("Boot"),
                env.windows_dir.join("Fonts"),
                env.windows_dir.join("assembly"),
            ],
        }
    }

    pub fn is_root(&self, path: &Path) -> bool {
        let path_n = normalize(path);
        self.allowed_roots.iter().any(|root| {
            normalize(root)
                .to_string_lossy()
                .eq_ignore_ascii_case(&path_n.to_string_lossy())
        })
    }

    pub fn check_delete(&self, path: &Path) -> Result<(), SafetyError> {
        let display = path.display().to_string();
        if path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(SafetyError::ParentSegment(display));
        }
        if is_browser_profile_data(path) {
            return Err(SafetyError::BrowserProfileData(display));
        }
        if self.is_root(path) {
            return Err(SafetyError::RootItself(display));
        }
        if self
            .user_content_prefixes
            .iter()
            .any(|prefix| starts_with_ignore_case(path, prefix))
        {
            return Err(SafetyError::ProtectedPath(display));
        }
        if self
            .critical_system_prefixes
            .iter()
            .any(|prefix| starts_with_ignore_case(path, prefix))
        {
            return Err(SafetyError::ProtectedPath(display));
        }
        if !self.is_under_allowed_root(path) {
            return Err(SafetyError::OutsideAllowedRoot(display));
        }
        if let Ok(meta) = fs::symlink_metadata(path) {
            if meta.file_type().is_symlink() {
                if let Ok(target) = fs::read_link(path) {
                    let resolved = if target.is_absolute() {
                        target
                    } else {
                        path.parent().unwrap_or(path).join(target)
                    };
                    if !self.is_under_allowed_root(&resolved) {
                        return Err(SafetyError::EscapingLink(display));
                    }
                }
            }
        }
        Ok(())
    }

    pub fn is_under_allowed_root(&self, path: &Path) -> bool {
        self.allowed_roots.iter().any(|root| {
            starts_with_ignore_case(path, root)
                && !normalize(path)
                    .to_string_lossy()
                    .eq_ignore_ascii_case(&normalize(root).to_string_lossy())
        })
    }
}

pub fn is_browser_profile_data(path: &Path) -> bool {
    path.components().any(|c| {
        c.as_os_str()
            .to_str()
            .map(|s| {
                let lower = s.to_ascii_lowercase();
                BROWSER_FORBIDDEN_NAMES.iter().any(|n| lower == *n)
            })
            .unwrap_or(false)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    fn policy_for(root: &Path) -> (ScanEnv, SafetyPolicy) {
        let env = ScanEnv::for_test(root);
        fs::create_dir_all(&env.user_temp).unwrap();
        fs::create_dir_all(env.documents_dir()).unwrap();
        fs::create_dir_all(env.windows_dir.join("System32")).unwrap();
        let policy = SafetyPolicy::from_env(&env, vec![env.user_temp.clone()]);
        (env, policy)
    }

    #[test]
    fn allows_file_inside_temp() {
        let dir = tempdir().unwrap();
        let (env, policy) = policy_for(dir.path());
        let file = env.user_temp.join("junk.tmp");
        fs::write(&file, b"x").unwrap();
        assert!(policy.check_delete(&file).is_ok());
    }

    #[test]
    fn refuses_temp_root_itself() {
        let dir = tempdir().unwrap();
        let (env, policy) = policy_for(dir.path());
        assert!(matches!(
            policy.check_delete(&env.user_temp),
            Err(SafetyError::RootItself(_))
        ));
    }

    #[test]
    fn refuses_documents() {
        let dir = tempdir().unwrap();
        let (env, policy) = policy_for(dir.path());
        let doc = env.documents_dir().join("thesis.docx");
        fs::write(&doc, b"keep").unwrap();
        assert!(matches!(
            policy.check_delete(&doc),
            Err(SafetyError::ProtectedPath(_))
        ));
    }

    #[test]
    fn refuses_system32() {
        let dir = tempdir().unwrap();
        let (env, _) = policy_for(dir.path());
        let system32 = env.windows_dir.join("System32");
        let policy = SafetyPolicy::from_env(&env, vec![system32.clone()]);
        let file = system32.join("kernel32.dll");
        fs::write(&file, b"nope").unwrap();
        assert!(matches!(
            policy.check_delete(&file),
            Err(SafetyError::ProtectedPath(_))
        ));
    }

    #[test]
    fn refuses_browser_cookies() {
        let dir = tempdir().unwrap();
        let (_env, policy) = policy_for(dir.path());
        let cookies = dir.path().join("Chrome").join("Default").join("Cookies");
        assert!(matches!(
            policy.check_delete(&cookies),
            Err(SafetyError::BrowserProfileData(_))
        ));
    }

    #[test]
    fn refuses_parent_segments() {
        let dir = tempdir().unwrap();
        let (env, policy) = policy_for(dir.path());
        let sneaky = env.user_temp.join("..").join("Documents").join("a.txt");
        assert!(matches!(
            policy.check_delete(&sneaky),
            Err(SafetyError::ParentSegment(_))
        ));
    }

    #[test]
    fn refuses_symlink_escape() {
        let dir = tempdir().unwrap();
        let (env, policy) = policy_for(dir.path());
        let secret = env.documents_dir().join("secret.txt");
        fs::write(&secret, b"secret").unwrap();
        let link = env.user_temp.join("escape");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&secret, &link).unwrap();
        #[cfg(windows)]
        std::os::windows::fs::symlink_file(&secret, &link).unwrap();
        assert!(matches!(
            policy.check_delete(&link),
            Err(SafetyError::EscapingLink(_))
        ));
    }
}

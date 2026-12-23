use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::categories::{self, CategoryId};
use crate::fsutil;
use crate::paths;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleKind {
    #[default]
    Daily,
    Weekly,
    IntervalHours,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub enabled_categories: Vec<CategoryId>,
    pub auto_clean_enabled: bool,
    pub schedule: ScheduleKind,
    pub interval_hours: u32,
    pub weekly_weekday: u8,
    pub size_threshold_mb: u64,
    pub log_max_age_days: u64,
    pub minimize_to_tray: bool,
    pub start_with_windows: bool,
    pub last_auto_clean_unix: Option<i64>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            enabled_categories: categories::default_enabled_ids(),
            auto_clean_enabled: false,
            schedule: ScheduleKind::Daily,
            interval_hours: 24,
            weekly_weekday: 0,
            size_threshold_mb: 512,
            log_max_age_days: 7,
            minimize_to_tray: true,
            start_with_windows: false,
            last_auto_clean_unix: None,
        }
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        paths::data_dir().join("config.json")
    }

    pub fn load() -> Self {
        match Self::load_from(&Self::config_path()) {
            Ok(cfg) => cfg,
            Err(err) => {
                if Self::config_path().exists() {
                    crate::diagnostics::log_error(&format!("config load failed: {err}"));
                }
                Self::default()
            }
        }
    }

    pub fn load_from(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
        let mut cfg: Self = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        cfg.sanitize();
        Ok(cfg)
    }

    pub fn sanitize(&mut self) {
        self.interval_hours = self.interval_hours.clamp(1, 168);
        self.size_threshold_mb = self.size_threshold_mb.clamp(16, 102_400);
        self.log_max_age_days = self.log_max_age_days.clamp(1, 90);
        self.weekly_weekday %= 7;
        if self.enabled_categories.is_empty() {
            self.enabled_categories = categories::default_enabled_ids();
        }
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&Self::config_path())
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut cfg = self.clone();
        cfg.sanitize();
        let raw = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
        fsutil::atomic_write(path, raw)
    }

    pub fn category_enabled(&self, id: CategoryId) -> bool {
        self.enabled_categories.contains(&id)
    }

    pub fn set_category_enabled(&mut self, id: CategoryId, enabled: bool) {
        if enabled {
            if !self.enabled_categories.contains(&id) {
                self.enabled_categories.push(id);
            }
        } else {
            self.enabled_categories.retain(|c| *c != id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn round_trip_config() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("config.json");
        let mut cfg = AppConfig::default();
        cfg.auto_clean_enabled = true;
        cfg.size_threshold_mb = 256;
        cfg.set_category_enabled(CategoryId::NpmCache, true);
        cfg.save_to(&path).unwrap();
        let loaded = AppConfig::load_from(&path).unwrap();
        assert!(loaded.auto_clean_enabled);
        assert_eq!(loaded.size_threshold_mb, 256);
        assert!(loaded.category_enabled(CategoryId::NpmCache));
        assert!(loaded.category_enabled(CategoryId::UserTemp));
    }

    #[test]
    fn missing_config_uses_defaults() {
        let cfg = AppConfig::load_from(Path::new("/definitely/missing/config.json"));
        assert!(cfg.is_err());
        let defaults = AppConfig::default();
        assert!(defaults.category_enabled(CategoryId::UserTemp));
        assert!(!defaults.category_enabled(CategoryId::CargoCache));
    }
}

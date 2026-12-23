use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::categories::CategoryId;
use crate::cleaner::CleanReport;
use crate::fsutil;
use crate::paths;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub timestamp: String,
    pub unix_secs: i64,
    pub reclaimed_bytes: u64,
    pub deleted_files: usize,
    pub skipped_locked: usize,
    pub skipped_unsafe: usize,
    pub dry_run: bool,
    pub trigger: String,
    pub categories: Vec<CategoryId>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HistoryLog {
    pub entries: Vec<HistoryEntry>,
}

impl HistoryLog {
    pub fn total_reclaimed(&self) -> u64 {
        self.entries
            .iter()
            .filter(|e| !e.dry_run)
            .map(|e| e.reclaimed_bytes)
            .sum()
    }
}

pub struct HistoryStore {
    path: PathBuf,
}

impl HistoryStore {
    pub fn new() -> Self {
        Self {
            path: paths::data_dir().join("history.json"),
        }
    }

    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> HistoryLog {
        match fs::read_to_string(&self.path) {
            Ok(raw) => match serde_json::from_str(&raw) {
                Ok(log) => log,
                Err(err) => {
                    crate::diagnostics::log_error(&format!("history load failed: {err}"));
                    HistoryLog::default()
                }
            },
            Err(_) => HistoryLog::default(),
        }
    }

    pub fn save(&self, log: &HistoryLog) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let raw = serde_json::to_string_pretty(log).map_err(|e| e.to_string())?;
        fsutil::atomic_write(&self.path, raw)
    }

    pub fn record(&self, report: &CleanReport, trigger: &str) -> Result<HistoryLog, String> {
        let mut log = self.load();
        let categories = report.categories.iter().map(|c| c.id).collect();
        log.entries.push(HistoryEntry {
            timestamp: chrono::Local::now().to_rfc3339(),
            unix_secs: chrono::Local::now().timestamp(),
            reclaimed_bytes: report.reclaimed_bytes,
            deleted_files: report.deleted_files,
            skipped_locked: report.skipped_locked,
            skipped_unsafe: report.skipped_unsafe,
            dry_run: report.dry_run,
            trigger: trigger.to_string(),
            categories,
        });
        if log.entries.len() > 250 {
            let extra = log.entries.len() - 250;
            log.entries.drain(0..extra);
        }
        self.save(&log)?;
        Ok(log)
    }
}

impl Default for HistoryStore {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaner::{CategoryCleanResult, CleanReport};
    use tempfile::tempdir;

    #[test]
    fn persists_history_and_totals() {
        let dir = tempdir().unwrap();
        let store = HistoryStore::at(dir.path().join("history.json"));
        let report = CleanReport {
            dry_run: false,
            reclaimed_bytes: 2048,
            deleted_files: 3,
            skipped_locked: 1,
            skipped_unsafe: 0,
            categories: vec![CategoryCleanResult {
                id: CategoryId::UserTemp,
                name: "User Temp".into(),
                reclaimed_bytes: 2048,
                deleted_files: 3,
                skipped_locked: 1,
                skipped_unsafe: 0,
                errors: vec![],
            }],
        };
        store.record(&report, "test").unwrap();
        let loaded = store.load();
        assert_eq!(loaded.entries.len(), 1);
        assert_eq!(loaded.total_reclaimed(), 2048);
        assert_eq!(loaded.entries[0].skipped_locked, 1);
    }
}

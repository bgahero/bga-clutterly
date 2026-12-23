use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::categories::{self, CategoryId, FileMatch};
use crate::paths::ScanEnv;
use crate::safety::{self, SafetyPolicy};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanFile {
    pub path: PathBuf,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryScan {
    pub id: CategoryId,
    pub name: String,
    pub description: String,
    pub requires_admin: bool,
    pub optional: bool,
    pub default_enabled: bool,
    pub available: bool,
    pub needs_elevation: bool,
    pub total_bytes: u64,
    pub file_count: usize,
    pub skipped_unsafe: usize,
    pub files: Vec<ScanFile>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanReport {
    pub scanned_at: String,
    pub is_elevated: bool,
    pub categories: Vec<CategoryScan>,
    pub total_bytes: u64,
    pub file_count: usize,
}

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub categories: Vec<CategoryId>,
    pub log_max_age_days: u64,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            categories: categories::default_enabled_ids(),
            log_max_age_days: 7,
        }
    }
}

pub fn scan(env: &ScanEnv, options: &ScanOptions) -> ScanReport {
    let mut categories_out = Vec::new();
    for spec in categories::catalog() {
        if !options.categories.contains(&spec.id) {
            continue;
        }
        categories_out.push(scan_category(env, spec.id, options.log_max_age_days));
    }
    let total_bytes = categories_out.iter().map(|c| c.total_bytes).sum();
    let file_count = categories_out.iter().map(|c| c.file_count).sum();
    ScanReport {
        scanned_at: chrono::Local::now().to_rfc3339(),
        is_elevated: env.is_elevated,
        categories: categories_out,
        total_bytes,
        file_count,
    }
}

pub fn scan_category(env: &ScanEnv, id: CategoryId, log_max_age_days: u64) -> CategoryScan {
    let spec = categories::spec(id);
    if id == CategoryId::RecycleBin {
        return scan_recycle_bin(env, &spec);
    }

    let roots = categories::roots_for(id, env);
    let mut notes = Vec::new();
    if roots.is_empty() {
        notes.push("No matching folders were found on this PC.".into());
    }
    let policy = SafetyPolicy::from_env(env, roots.clone());
    let mut files = Vec::new();
    let mut skipped_unsafe = 0usize;
    let match_kind = match spec.match_kind {
        FileMatch::OlderThanDays(_) => FileMatch::OlderThanDays(log_max_age_days),
        other => other,
    };

    for root in &roots {
        collect_files(
            root,
            &policy,
            match_kind,
            log_max_age_days,
            &mut files,
            &mut skipped_unsafe,
        );
    }

    let total_bytes = files.iter().map(|f| f.size).sum();
    let file_count = files.len();
    let needs_elevation = spec.requires_admin && !env.is_elevated;
    if needs_elevation {
        notes.push("Administrator rights are required to clean every file in this category.".into());
    }

    CategoryScan {
        id,
        name: spec.name.to_string(),
        description: spec.description.to_string(),
        requires_admin: spec.requires_admin,
        optional: spec.optional,
        default_enabled: spec.default_enabled,
        available: !roots.is_empty() || file_count > 0,
        needs_elevation,
        total_bytes,
        file_count,
        skipped_unsafe,
        files,
        notes,
    }
}

fn collect_files(
    root: &Path,
    policy: &SafetyPolicy,
    match_kind: FileMatch,
    log_max_age_days: u64,
    files: &mut Vec<ScanFile>,
    skipped_unsafe: &mut usize,
) {
    if !root.exists() {
        return;
    }
    let walker = WalkDir::new(root).follow_links(false).into_iter();
    for entry in walker.filter_map(|e| e.ok()) {
        let path = entry.path();
        if path == root {
            continue;
        }
        let file_type = entry.file_type();
        if file_type.is_symlink() {
            *skipped_unsafe += 1;
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        if safety::is_browser_profile_data(path) {
            *skipped_unsafe += 1;
            continue;
        }
        if policy.check_delete(path).is_err() {
            *skipped_unsafe += 1;
            continue;
        }
        if !categories::file_matches(path, match_kind, log_max_age_days) {
            continue;
        }
        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        files.push(ScanFile {
            path: path.to_path_buf(),
            size,
        });
    }
}

fn scan_recycle_bin(env: &ScanEnv, spec: &categories::CategorySpec) -> CategoryScan {
    if let Some(mock) = &env.recycle_bin_mock {
        let mut files = Vec::new();
        let mut skipped_unsafe = 0usize;
        if mock.exists() {
            let policy = SafetyPolicy::from_env(env, vec![mock.clone()]);
            collect_files(
                mock,
                &policy,
                FileMatch::Any,
                7,
                &mut files,
                &mut skipped_unsafe,
            );
        }
        let total_bytes = files.iter().map(|f| f.size).sum();
        let file_count = files.len();
        return CategoryScan {
            id: spec.id,
            name: spec.name.to_string(),
            description: spec.description.to_string(),
            requires_admin: spec.requires_admin,
            optional: spec.optional,
            default_enabled: spec.default_enabled,
            available: mock.exists(),
            needs_elevation: false,
            total_bytes,
            file_count,
            skipped_unsafe,
            files,
            notes: Vec::new(),
        };
    }

    let info = crate::system::recycle_bin_info();
    CategoryScan {
        id: spec.id,
        name: spec.name.to_string(),
        description: spec.description.to_string(),
        requires_admin: spec.requires_admin,
        optional: spec.optional,
        default_enabled: spec.default_enabled,
        available: true,
        needs_elevation: false,
        total_bytes: info.bytes,
        file_count: info.items as usize,
        skipped_unsafe: 0,
        files: Vec::new(),
        notes: if info.items == 0 {
            vec!["The Recycle Bin is empty.".into()]
        } else {
            Vec::new()
        },
    }
}

pub fn directory_size(path: &Path) -> u64 {
    if !path.exists() {
        return 0;
    }
    WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

pub fn newest_mtime(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok()?.modified().ok()
}

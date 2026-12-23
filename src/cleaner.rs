use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::categories::CategoryId;
use crate::paths::ScanEnv;
use crate::safety::SafetyPolicy;
use crate::scanner::{CategoryScan, ScanReport};

#[derive(Debug, Clone)]
pub struct CleanOptions {
    pub dry_run: bool,
    pub categories: Vec<CategoryId>,
}

impl Default for CleanOptions {
    fn default() -> Self {
        Self {
            dry_run: false,
            categories: crate::categories::default_enabled_ids(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CategoryCleanResult {
    pub id: CategoryId,
    pub name: String,
    pub reclaimed_bytes: u64,
    pub deleted_files: usize,
    pub skipped_locked: usize,
    pub skipped_unsafe: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CleanReport {
    pub dry_run: bool,
    pub reclaimed_bytes: u64,
    pub deleted_files: usize,
    pub skipped_locked: usize,
    pub skipped_unsafe: usize,
    pub categories: Vec<CategoryCleanResult>,
}

pub fn clean(env: &ScanEnv, scan: &ScanReport, options: &CleanOptions) -> CleanReport {
    let mut report = CleanReport {
        dry_run: options.dry_run,
        ..CleanReport::default()
    };
    for category in &scan.categories {
        if !options.categories.contains(&category.id) {
            continue;
        }
        let result = clean_category(env, category, options.dry_run);
        report.reclaimed_bytes += result.reclaimed_bytes;
        report.deleted_files += result.deleted_files;
        report.skipped_locked += result.skipped_locked;
        report.skipped_unsafe += result.skipped_unsafe;
        report.categories.push(result);
    }
    report
}

fn clean_category(env: &ScanEnv, category: &CategoryScan, dry_run: bool) -> CategoryCleanResult {
    let mut result = CategoryCleanResult {
        id: category.id,
        name: category.name.clone(),
        ..CategoryCleanResult::default()
    };

    if category.id == CategoryId::RecycleBin && env.recycle_bin_mock.is_none() {
        if dry_run {
            result.reclaimed_bytes = category.total_bytes;
            result.deleted_files = category.file_count;
            return result;
        }
        match crate::system::empty_recycle_bin() {
            Ok(()) => {
                result.reclaimed_bytes = category.total_bytes;
                result.deleted_files = category.file_count;
            }
            Err(err) => result.errors.push(err),
        }
        return result;
    }

    let roots = if category.id == CategoryId::RecycleBin {
        env.recycle_bin_mock.clone().into_iter().collect()
    } else {
        crate::categories::roots_for(category.id, env)
    };
    let policy = SafetyPolicy::from_env(env, roots.clone());

    for file in &category.files {
        match policy.check_delete(&file.path) {
            Ok(()) => {
                if dry_run {
                    result.reclaimed_bytes += file.size;
                    result.deleted_files += 1;
                    continue;
                }
                match delete_file(&file.path) {
                    DeleteOutcome::Deleted => {
                        result.reclaimed_bytes += file.size;
                        result.deleted_files += 1;
                    }
                    DeleteOutcome::SkippedLocked => result.skipped_locked += 1,
                    DeleteOutcome::Error(err) => result.errors.push(err),
                }
            }
            Err(_) => result.skipped_unsafe += 1,
        }
    }

    if !dry_run {
        for root in roots {
            remove_empty_dirs(&root, &policy);
        }
    }
    result
}

enum DeleteOutcome {
    Deleted,
    SkippedLocked,
    Error(String),
}

fn delete_file(path: &Path) -> DeleteOutcome {
    match fs::remove_file(path) {
        Ok(()) => DeleteOutcome::Deleted,
        Err(err) if is_locked_or_denied(&err) => DeleteOutcome::SkippedLocked,
        Err(err) if err.kind() == io::ErrorKind::NotFound => DeleteOutcome::Deleted,
        Err(err) => DeleteOutcome::Error(format!("{}: {err}", path.display())),
    }
}

fn is_locked_or_denied(err: &io::Error) -> bool {
    if matches!(
        err.kind(),
        io::ErrorKind::PermissionDenied | io::ErrorKind::WouldBlock
    ) {
        return true;
    }
    matches!(err.raw_os_error(), Some(5 | 32 | 33))
}

fn remove_empty_dirs(root: &Path, policy: &SafetyPolicy) {
    if !root.is_dir() {
        return;
    }
    let mut dirs: Vec<PathBuf> = walkdir::WalkDir::new(root)
        .follow_links(false)
        .contents_first(true)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_dir())
        .map(|e| e.path().to_path_buf())
        .collect();
    dirs.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    for dir in dirs {
        if dir == root {
            continue;
        }
        if policy.check_delete(&dir).is_err() && !policy.is_under_allowed_root(&dir) {
            continue;
        }
        let _ = fs::remove_dir(&dir);
    }
}

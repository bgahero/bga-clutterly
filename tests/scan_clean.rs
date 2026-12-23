use std::fs;
use std::path::Path;

use bga_clutterly::categories::CategoryId;
use bga_clutterly::cleaner::{clean, CleanOptions};
use bga_clutterly::scanner::{scan, ScanOptions};
use bga_clutterly::ScanEnv;
use tempfile::tempdir;

fn write_file(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, bytes).unwrap();
}

fn fixture_env() -> (tempfile::TempDir, ScanEnv) {
    let dir = tempdir().unwrap();
    let env = ScanEnv::for_test(dir.path());
    write_file(&env.user_temp.join("a.tmp"), &[1u8; 100]);
    write_file(&env.user_temp.join("nested").join("b.tmp"), &[2u8; 50]);
    write_file(&env.windows_temp.join("win.tmp"), &[3u8; 80]);
    write_file(&env.documents_dir().join("keep.docx"), b"do-not-delete");
    write_file(
        &env.local_app_data
            .join("Microsoft")
            .join("Windows")
            .join("Explorer")
            .join("thumbcache_256.db"),
        &[4u8; 40],
    );
    write_file(
        &env.local_app_data
            .join("Microsoft")
            .join("Windows")
            .join("Explorer")
            .join("desktop.ini"),
        b"keep-explorer-meta",
    );
    write_file(
        &env.local_app_data
            .join("Google")
            .join("Chrome")
            .join("User Data")
            .join("Default")
            .join("Cache")
            .join("data_0"),
        &[5u8; 70],
    );
    write_file(
        &env.local_app_data
            .join("Google")
            .join("Chrome")
            .join("User Data")
            .join("Default")
            .join("Cookies"),
        b"session-cookie",
    );
    write_file(
        &env.local_app_data
            .join("Google")
            .join("Chrome")
            .join("User Data")
            .join("Default")
            .join("History"),
        b"history",
    );
    write_file(
        &env.recycle_bin_mock.as_ref().unwrap().join("old.txt"),
        &[6u8; 25],
    );
    (dir, env)
}

#[test]
fn scan_reports_sizes_and_counts_without_touching_documents_or_cookies() {
    let (_dir, env) = fixture_env();
    let report = scan(
        &env,
        &ScanOptions {
            categories: vec![
                CategoryId::UserTemp,
                CategoryId::WindowsTemp,
                CategoryId::ThumbnailCache,
                CategoryId::BrowserCache,
                CategoryId::RecycleBin,
            ],
            log_max_age_days: 7,
        },
    );

    let user_temp = report
        .categories
        .iter()
        .find(|c| c.id == CategoryId::UserTemp)
        .unwrap();
    assert_eq!(user_temp.file_count, 2);
    assert_eq!(user_temp.total_bytes, 150);

    let thumbs = report
        .categories
        .iter()
        .find(|c| c.id == CategoryId::ThumbnailCache)
        .unwrap();
    assert_eq!(thumbs.file_count, 1);
    assert_eq!(thumbs.total_bytes, 40);

    let browser = report
        .categories
        .iter()
        .find(|c| c.id == CategoryId::BrowserCache)
        .unwrap();
    assert_eq!(browser.file_count, 1);
    assert_eq!(browser.total_bytes, 70);
    assert!(browser
        .files
        .iter()
        .all(|f| !f.path.ends_with("Cookies") && !f.path.ends_with("History")));

    assert!(env.documents_dir().join("keep.docx").exists());
    assert!(env
        .local_app_data
        .join("Google/Chrome/User Data/Default/Cookies")
        .exists());
}

#[test]
fn clean_deletes_scanned_junk_and_leaves_protected_files() {
    let (_dir, env) = fixture_env();
    let options = ScanOptions {
        categories: vec![
            CategoryId::UserTemp,
            CategoryId::BrowserCache,
            CategoryId::RecycleBin,
        ],
        log_max_age_days: 7,
    };
    let report = scan(&env, &options);
    let cleaned = clean(
        &env,
        &report,
        &CleanOptions {
            dry_run: false,
            categories: options.categories.clone(),
        },
    );
    assert_eq!(cleaned.reclaimed_bytes, 150 + 70 + 25);
    assert!(!env.user_temp.join("a.tmp").exists());
    assert!(env.user_temp.exists());
    assert!(env.documents_dir().join("keep.docx").exists());
    assert!(env
        .local_app_data
        .join("Google/Chrome/User Data/Default/Cookies")
        .exists());
    assert!(env
        .local_app_data
        .join("Google/Chrome/User Data/Default/History")
        .exists());
}

#[test]
fn dry_run_does_not_delete() {
    let (_dir, env) = fixture_env();
    let options = ScanOptions {
        categories: vec![CategoryId::UserTemp],
        log_max_age_days: 7,
    };
    let report = scan(&env, &options);
    let cleaned = clean(
        &env,
        &report,
        &CleanOptions {
            dry_run: true,
            categories: options.categories.clone(),
        },
    );
    assert!(cleaned.dry_run);
    assert_eq!(cleaned.reclaimed_bytes, 150);
    assert!(env.user_temp.join("a.tmp").exists());
}

#[test]
fn locked_or_undeletable_files_are_skipped() {
    let dir = tempdir().unwrap();
    let env = ScanEnv::for_test(dir.path());
    let locked_dir = env.user_temp.join("locked");
    write_file(&locked_dir.join("busy.tmp"), &[9u8; 16]);

    let report = scan(
        &env,
        &ScanOptions {
            categories: vec![CategoryId::UserTemp],
            log_max_age_days: 7,
        },
    );
    assert_eq!(report.file_count, 1);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&locked_dir).unwrap().permissions();
        perms.set_mode(0o555);
        fs::set_permissions(&locked_dir, perms).unwrap();
    }

    let cleaned = clean(
        &env,
        &report,
        &CleanOptions {
            dry_run: false,
            categories: vec![CategoryId::UserTemp],
        },
    );

    #[cfg(unix)]
    {
        assert_eq!(cleaned.skipped_locked, 1);
        assert!(locked_dir.join("busy.tmp").exists());
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&locked_dir).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&locked_dir, perms).unwrap();
    }
    #[cfg(not(unix))]
    {
        let _ = cleaned;
    }
}

#[test]
fn scan_does_not_follow_symlink_escape() {
    let dir = tempdir().unwrap();
    let env = ScanEnv::for_test(dir.path());
    write_file(&env.documents_dir().join("secret.txt"), b"secret-bytes");
    fs::create_dir_all(&env.user_temp).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(
        env.documents_dir().join("secret.txt"),
        env.user_temp.join("escape-link"),
    )
    .unwrap();

    let report = scan(
        &env,
        &ScanOptions {
            categories: vec![CategoryId::UserTemp],
            log_max_age_days: 7,
        },
    );
    assert_eq!(report.file_count, 0);
    assert!(env.documents_dir().join("secret.txt").exists());
}

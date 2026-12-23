use bga_clutterly::categories::CategoryId;
use bga_clutterly::cleaner::{CategoryCleanResult, CleanReport};
use bga_clutterly::config::AppConfig;
use bga_clutterly::history::HistoryStore;
use tempfile::tempdir;

#[test]
fn config_persistence_round_trip() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("BGA-Clutterly").join("config.json");
    let mut cfg = AppConfig::default();
    cfg.auto_clean_enabled = true;
    cfg.size_threshold_mb = 128;
    cfg.interval_hours = 12;
    cfg.set_category_enabled(CategoryId::DiscordCache, true);
    cfg.save_to(&path).unwrap();

    let loaded = AppConfig::load_from(&path).unwrap();
    assert!(loaded.auto_clean_enabled);
    assert_eq!(loaded.size_threshold_mb, 128);
    assert_eq!(loaded.interval_hours, 12);
    assert!(loaded.category_enabled(CategoryId::DiscordCache));
    assert!(loaded.category_enabled(CategoryId::BrowserCache));
}

#[test]
fn history_persistence_tracks_reclaimed_space() {
    let dir = tempdir().unwrap();
    let store = HistoryStore::at(dir.path().join("history.json"));
    let first = CleanReport {
        dry_run: false,
        reclaimed_bytes: 1000,
        deleted_files: 2,
        skipped_locked: 0,
        skipped_unsafe: 0,
        categories: vec![CategoryCleanResult {
            id: CategoryId::UserTemp,
            name: "User Temp".into(),
            reclaimed_bytes: 1000,
            deleted_files: 2,
            skipped_locked: 0,
            skipped_unsafe: 0,
            errors: vec![],
        }],
    };
    let second = CleanReport {
        dry_run: false,
        reclaimed_bytes: 500,
        deleted_files: 1,
        skipped_locked: 1,
        skipped_unsafe: 0,
        categories: vec![CategoryCleanResult {
            id: CategoryId::BrowserCache,
            name: "Browser caches".into(),
            reclaimed_bytes: 500,
            deleted_files: 1,
            skipped_locked: 1,
            skipped_unsafe: 0,
            errors: vec![],
        }],
    };
    store.record(&first, "test").unwrap();
    store.record(&second, "test").unwrap();
    let log = store.load();
    assert_eq!(log.entries.len(), 2);
    assert_eq!(log.total_reclaimed(), 1500);
}

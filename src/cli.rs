use clap::Parser;

use crate::categories::CategoryId;
use crate::cleaner::{clean, CleanOptions};
use crate::config::AppConfig;
use crate::format::format_bytes;
use crate::history::HistoryStore;
use crate::paths::ScanEnv;
use crate::scanner::{scan, ScanOptions};
use crate::scheduler;

#[derive(Debug, Parser)]
#[command(
    name = "bga-clutterly",
    about = "BGA-Clutterly PC Cleaner & Optimizer. Scan and clean junk files on Windows 10/11, with optional headless automation."
)]
pub struct Cli {
    /// Scan reclaimable junk and print a per-category report.
    #[arg(long)]
    pub scan: bool,

    /// Scan first, then delete selected junk. Requires --yes unless --dry-run is set.
    #[arg(long)]
    pub clean: bool,

    /// Run keep-clean automation using saved schedule and size-threshold settings.
    #[arg(long)]
    pub auto: bool,

    /// Show what would be deleted without removing files.
    #[arg(long)]
    pub dry_run: bool,

    /// Confirm a headless clean. Required with --clean.
    #[arg(long)]
    pub yes: bool,

    /// Print machine-readable JSON.
    #[arg(long)]
    pub json: bool,

    /// Comma-separated category ids to include.
    #[arg(long, value_delimiter = ',')]
    pub categories: Vec<String>,

    /// Install a Windows Task Scheduler job for --auto.
    #[arg(long)]
    pub install_task: bool,

    /// Remove BGA-Clutterly scheduled tasks.
    #[arg(long)]
    pub remove_task: bool,
}

impl Cli {
    pub fn is_headless(&self) -> bool {
        self.scan
            || self.clean
            || self.auto
            || self.install_task
            || self.remove_task
            || self.dry_run
    }
}

pub fn run(cli: Cli) -> i32 {
    if cli.install_task {
        return match std::env::current_exe()
            .map_err(|e| e.to_string())
            .and_then(|exe| scheduler::install_scheduled_task(&exe, &AppConfig::load()))
        {
            Ok(msg) => {
                println!("{msg}");
                0
            }
            Err(err) => {
                eprintln!("{err}");
                1
            }
        };
    }
    if cli.remove_task {
        return match scheduler::remove_scheduled_task() {
            Ok(msg) => {
                println!("{msg}");
                0
            }
            Err(err) => {
                eprintln!("{err}");
                1
            }
        };
    }

    let env = ScanEnv::detect();
    let mut config = AppConfig::load();
    let categories = resolve_categories(&cli, &config);
    let scan_options = ScanOptions {
        categories: categories.clone(),
        log_max_age_days: config.log_max_age_days,
    };

    if cli.auto {
        let temp_bytes = crate::system::temp_usage_bytes(&env);
        let now = chrono::Local::now().timestamp();
        if !scheduler::should_run_scheduled_auto_clean(&config, temp_bytes, now) {
            if cli.json {
                println!(
                    "{}",
                    serde_json::json!({
                        "ran": false,
                        "reason": "threshold and schedule not reached",
                        "temp_bytes": temp_bytes
                    })
                );
            } else {
                println!(
                    "Auto-clean skipped: temp usage is {} and the schedule is not due.",
                    format_bytes(temp_bytes)
                );
            }
            return 0;
        }
    }

    let report = scan(&env, &scan_options);
    if cli.json && (cli.scan || cli.dry_run) && !cli.clean && !cli.auto {
        println!("{}", serde_json::to_string_pretty(&report).unwrap_or_default());
        return 0;
    }
    if !cli.json {
        print_scan(&report);
    }

    let wants_clean = cli.clean || cli.auto;
    if !wants_clean {
        return 0;
    }
    if cli.clean && !cli.yes && !cli.dry_run {
        eprintln!("Scan complete. Re-run with --clean --yes to delete the files listed above.");
        return 2;
    }

    let clean_report = clean(
        &env,
        &report,
        &CleanOptions {
            dry_run: cli.dry_run,
            categories,
        },
    );
    if !cli.dry_run {
        let _ = HistoryStore::new().record(&clean_report, if cli.auto { "auto" } else { "cli" });
        if cli.auto {
            config.last_auto_clean_unix = Some(chrono::Local::now().timestamp());
            let _ = config.save();
        }
    }
    if cli.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "scan": report,
                "clean": clean_report
            }))
            .unwrap_or_default()
        );
    } else {
        print_clean(&clean_report);
    }
    0
}

fn resolve_categories(cli: &Cli, config: &AppConfig) -> Vec<CategoryId> {
    if cli.categories.is_empty() {
        return config.enabled_categories.clone();
    }
    cli.categories
        .iter()
        .filter_map(|name| CategoryId::parse(name))
        .collect()
}

fn print_scan(report: &crate::scanner::ScanReport) {
    println!("BGA-Clutterly scan");
    println!(
        "Elevated: {}",
        if report.is_elevated { "yes" } else { "no" }
    );
    println!(
        "Reclaimable: {} across {}",
        format_bytes(report.total_bytes),
        crate::format::format_count(report.file_count, "file", "files")
    );
    println!();
    for category in &report.categories {
        let admin = if category.requires_admin {
            " [admin]"
        } else {
            ""
        };
        println!(
            "- {}{}: {} in {}",
            category.name,
            admin,
            format_bytes(category.total_bytes),
            crate::format::format_count(category.file_count, "file", "files")
        );
        if category.needs_elevation {
            println!("    needs administrator rights for a full clean");
        }
        for note in &category.notes {
            println!("    {note}");
        }
    }
}

fn print_clean(report: &crate::cleaner::CleanReport) {
    println!();
    if report.dry_run {
        println!(
            "Dry run: would reclaim {} from {}",
            format_bytes(report.reclaimed_bytes),
            crate::format::format_count(report.deleted_files, "file", "files")
        );
    } else {
        println!(
            "Cleaned {} from {}",
            format_bytes(report.reclaimed_bytes),
            crate::format::format_count(report.deleted_files, "file", "files")
        );
    }
    if report.skipped_locked > 0 {
        println!(
            "Skipped {} locked or in-use files.",
            report.skipped_locked
        );
    }
    if report.skipped_unsafe > 0 {
        println!(
            "Skipped {} files blocked by safety guards.",
            report.skipped_unsafe
        );
    }
}

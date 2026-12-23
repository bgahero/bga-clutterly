use std::path::Path;
#[cfg(windows)]
use std::time::Duration;

use crate::config::{AppConfig, ScheduleKind};
#[cfg(windows)]
use crate::process;

pub const TASK_NAME: &str = "BGA-Clutterly-AutoClean";
pub const LOGON_TASK_NAME: &str = "BGA-Clutterly-LogonClean";
pub const THRESHOLD_COOLDOWN_SECS: i64 = 30 * 60;
#[cfg(windows)]
const SCHTASKS_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoCleanMode {
    /// In-app monitor: enabling the feature must not immediately wipe temp files.
    Interactive,
    /// Task Scheduler / `--auto`: a never-run job is due on first launch.
    Scheduled,
}

pub fn should_auto_clean(config: &AppConfig, temp_bytes: u64, now_unix: i64) -> bool {
    evaluate_auto_clean(config, temp_bytes, now_unix, AutoCleanMode::Interactive)
}

pub fn should_run_scheduled_auto_clean(config: &AppConfig, temp_bytes: u64, now_unix: i64) -> bool {
    evaluate_auto_clean(config, temp_bytes, now_unix, AutoCleanMode::Scheduled)
}

pub fn evaluate_auto_clean(
    config: &AppConfig,
    temp_bytes: u64,
    now_unix: i64,
    mode: AutoCleanMode,
) -> bool {
    if !config.auto_clean_enabled {
        return false;
    }
    let threshold = config.size_threshold_mb.saturating_mul(1024 * 1024);
    if threshold > 0 && temp_bytes >= threshold && threshold_cooldown_elapsed(config, now_unix) {
        return true;
    }
    match config.last_auto_clean_unix {
        None => mode == AutoCleanMode::Scheduled,
        Some(last) => now_unix.saturating_sub(last) >= schedule_interval_secs(config),
    }
}

fn threshold_cooldown_elapsed(config: &AppConfig, now_unix: i64) -> bool {
    match config.last_auto_clean_unix {
        None => true,
        Some(last) => now_unix.saturating_sub(last) >= THRESHOLD_COOLDOWN_SECS,
    }
}

pub fn schedule_interval_secs(config: &AppConfig) -> i64 {
    match config.schedule {
        ScheduleKind::Daily => 24 * 60 * 60,
        ScheduleKind::Weekly => 7 * 24 * 60 * 60,
        ScheduleKind::IntervalHours => (config.interval_hours.max(1) as i64) * 60 * 60,
    }
}

pub fn install_scheduled_task(exe: &Path, config: &AppConfig) -> Result<String, String> {
    #[cfg(windows)]
    {
        windows_install_task(exe, config)
    }
    #[cfg(not(windows))]
    {
        let _ = (exe, config);
        Err("Windows Task Scheduler integration is only available on Windows.".into())
    }
}

pub fn remove_scheduled_task() -> Result<String, String> {
    #[cfg(windows)]
    {
        windows_remove_task()
    }
    #[cfg(not(windows))]
    {
        Err("Windows Task Scheduler integration is only available on Windows.".into())
    }
}

pub fn scheduled_task_installed() -> Result<bool, String> {
    #[cfg(windows)]
    {
        query_task(TASK_NAME)
    }
    #[cfg(not(windows))]
    {
        Ok(false)
    }
}

#[cfg(windows)]
fn windows_install_task(exe: &Path, config: &AppConfig) -> Result<String, String> {
    let tr = format!("\"{}\" --auto", exe.display());
    let mut args = vec![
        "/Create".to_string(),
        "/F".to_string(),
        "/TN".to_string(),
        TASK_NAME.to_string(),
        "/TR".to_string(),
        tr,
        "/RL".to_string(),
        "LIMITED".to_string(),
    ];
    match config.schedule {
        ScheduleKind::Daily => {
            args.extend(["/SC".into(), "DAILY".into(), "/ST".into(), "09:00".into()]);
        }
        ScheduleKind::Weekly => {
            let day = match config.weekly_weekday {
                1 => "MON",
                2 => "TUE",
                3 => "WED",
                4 => "THU",
                5 => "FRI",
                6 => "SAT",
                _ => "SUN",
            };
            args.extend([
                "/SC".into(),
                "WEEKLY".into(),
                "/D".into(),
                day.into(),
                "/ST".into(),
                "09:00".into(),
            ]);
        }
        ScheduleKind::IntervalHours => {
            args.extend([
                "/SC".into(),
                "HOURLY".into(),
                "/MO".into(),
                config.interval_hours.max(1).to_string(),
            ]);
        }
    }
    run_schtasks(&args)?;

    if config.start_with_windows {
        let logon_tr = format!("\"{}\" --auto", exe.display());
        run_schtasks(&[
            "/Create".into(),
            "/F".into(),
            "/TN".into(),
            LOGON_TASK_NAME.into(),
            "/TR".into(),
            logon_tr,
            "/SC".into(),
            "ONLOGON".into(),
            "/RL".into(),
            "LIMITED".into(),
        ])?;
    } else {
        let _ = run_schtasks(&[
            "/Delete".into(),
            "/F".into(),
            "/TN".into(),
            LOGON_TASK_NAME.into(),
        ]);
    }
    Ok(format!("Installed scheduled task '{TASK_NAME}'."))
}

#[cfg(windows)]
fn windows_remove_task() -> Result<String, String> {
    let _ = run_schtasks(&[
        "/Delete".into(),
        "/F".into(),
        "/TN".into(),
        TASK_NAME.into(),
    ]);
    let _ = run_schtasks(&[
        "/Delete".into(),
        "/F".into(),
        "/TN".into(),
        LOGON_TASK_NAME.into(),
    ]);
    match query_task(TASK_NAME) {
        Ok(false) => Ok("Removed BGA-Clutterly scheduled tasks.".into()),
        Ok(true) => Err("Windows still reports the auto-clean task as installed.".into()),
        Err(err) => Err(err),
    }
}

#[cfg(windows)]
fn query_task(name: &str) -> Result<bool, String> {
    let mut cmd = process::hidden_command("schtasks");
    cmd.args(["/Query", "/TN", name]);
    let output = process::output_timeout(&mut cmd, SCHTASKS_TIMEOUT)?;
    Ok(output.status.success())
}

#[cfg(windows)]
fn run_schtasks(args: &[String]) -> Result<(), String> {
    let mut cmd = process::hidden_command("schtasks");
    cmd.args(args);
    let output = process::output_timeout(&mut cmd, SCHTASKS_TIMEOUT)?;
    if output.status.success() {
        Ok(())
    } else {
        Err(schtasks_message(&output))
    }
}

#[cfg(windows)]
fn schtasks_message(output: &std::process::Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if !stderr.is_empty() {
        stderr
    } else if !stdout.is_empty() {
        stdout
    } else {
        format!("schtasks exited with {}", output.status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;

    #[test]
    fn threshold_triggers_before_schedule() {
        let mut cfg = AppConfig::default();
        cfg.auto_clean_enabled = true;
        cfg.size_threshold_mb = 1;
        cfg.last_auto_clean_unix = Some(1_000);
        assert!(should_auto_clean(
            &cfg,
            2 * 1024 * 1024,
            1_000 + THRESHOLD_COOLDOWN_SECS
        ));
    }

    #[test]
    fn threshold_respects_cooldown_after_a_clean() {
        let mut cfg = AppConfig::default();
        cfg.auto_clean_enabled = true;
        cfg.size_threshold_mb = 1;
        cfg.last_auto_clean_unix = Some(1_000);
        assert!(!should_auto_clean(&cfg, 2 * 1024 * 1024, 1_100));
    }

    #[test]
    fn enabling_interactive_auto_clean_does_not_run_immediately() {
        let mut cfg = AppConfig::default();
        cfg.auto_clean_enabled = true;
        cfg.size_threshold_mb = 10_000;
        assert!(!should_auto_clean(&cfg, 0, 10_000));
        assert!(should_run_scheduled_auto_clean(&cfg, 0, 10_000));
    }

    #[test]
    fn disabled_auto_clean_never_runs() {
        let cfg = AppConfig::default();
        assert!(!should_auto_clean(&cfg, u64::MAX, i64::MAX));
        assert!(!should_run_scheduled_auto_clean(&cfg, u64::MAX, i64::MAX));
    }

    #[test]
    fn daily_schedule_waits_a_day() {
        let mut cfg = AppConfig::default();
        cfg.auto_clean_enabled = true;
        cfg.size_threshold_mb = 10_000;
        cfg.last_auto_clean_unix = Some(10_000);
        assert!(!should_auto_clean(&cfg, 0, 10_000 + 60));
        assert!(should_auto_clean(&cfg, 0, 10_000 + 24 * 60 * 60));
    }
}

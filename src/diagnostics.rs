use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::paths;

static LOG_LOCK: Mutex<()> = Mutex::new(());

pub fn error_log_path() -> PathBuf {
    paths::data_dir().join("error.log")
}

/// Install a panic hook that appends the panic payload and a captured backtrace
/// to `%APPDATA%\BGA-Clutterly\error.log`.
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let backtrace = std::backtrace::Backtrace::force_capture();
        let message = format!("panic: {info}\n{backtrace}");
        let _ = append_error_log(&error_log_path(), &message);
        eprintln!("BGA-Clutterly {message}");
    }));
}

pub fn log_error(message: &str) {
    let _ = append_error_log(&error_log_path(), message);
}

pub fn append_error_log(path: &Path, message: &str) -> Result<(), String> {
    let _guard = LOG_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    writeln!(file, "[{stamp}] {message}").map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn writes_error_log_lines() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("error.log");
        append_error_log(&path, "keep-clean failed").unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("keep-clean failed"));
    }
}

use std::fs;
use std::path::{Path, PathBuf};

/// Write `contents` to `path` without leaving a truncated file if the process dies mid-save.
pub fn atomic_write(path: &Path, contents: impl AsRef<[u8]>) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = sidecar(path, "tmp");
    fs::write(&tmp, contents.as_ref()).map_err(|e| e.to_string())?;

    if path.exists() {
        let bak = sidecar(path, "bak");
        let _ = fs::remove_file(&bak);
        fs::rename(path, &bak).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            e.to_string()
        })?;
        match fs::rename(&tmp, path) {
            Ok(()) => {
                let _ = fs::remove_file(&bak);
                Ok(())
            }
            Err(err) => {
                let _ = fs::rename(&bak, path);
                let _ = fs::remove_file(&tmp);
                Err(err.to_string())
            }
        }
    } else {
        fs::rename(&tmp, path).map_err(|e| e.to_string())
    }
}

fn sidecar(path: &Path, ext: &str) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| "data".into());
    name.push(format!(".{ext}"));
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn overwrites_existing_file() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("config.json");
        atomic_write(&path, b"one").unwrap();
        atomic_write(&path, b"two").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "two");
        assert!(!sidecar(&path, "tmp").exists());
        assert!(!sidecar(&path, "bak").exists());
    }
}

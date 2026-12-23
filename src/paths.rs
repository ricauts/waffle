//! Standard Windows AppData storage paths (`%LOCALAPPDATA%\Waffle`) with safe automatic migration
//! from legacy repository-relative folders so installed shortcuts work from any working directory.

use std::fs;
use std::path::{Path, PathBuf};

/// Root user data folder: `%LOCALAPPDATA%\Waffle` on Windows (or `~/.local/share/waffle` elsewhere).
pub fn app_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let dir = PathBuf::from(local).join("Waffle");
            let _ = fs::create_dir_all(&dir);
            return dir;
        }
    }
    let fallback = PathBuf::from(".");
    fallback
}

/// Standard user-scoped Windows install folder: `%LOCALAPPDATA%\Programs\Waffle`.
pub fn install_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local).join("Programs").join("Waffle");
        }
    }
    app_data_dir()
}

pub fn config_file() -> PathBuf {
    app_data_dir().join("config.json")
}

pub fn memory_file() -> PathBuf {
    app_data_dir().join("memory.json")
}

/// Voiceprints of the people Waffle was asked to remember, encrypted.
pub fn voices_file() -> PathBuf {
    app_data_dir().join("voices.dat")
}

pub fn meetings_dir() -> PathBuf {
    let d = app_data_dir().join("meetings");
    let _ = fs::create_dir_all(&d);
    d
}

pub fn plugins_dir() -> PathBuf {
    let d = app_data_dir().join("plugins");
    let _ = fs::create_dir_all(&d);
    d
}

/// One-time safe migration: if legacy `config.json`, `memory.json`, `meetings/`, or `plugins/`
/// exist in the current working directory and aren't yet in `%LOCALAPPDATA%\Waffle`, copy them
/// cleanly so users keep their existing settings, recordings, and downloaded Whisper models!
pub fn migrate_legacy_cwd_data() {
    let target = app_data_dir();
    let Ok(cwd) = std::env::current_dir() else {
        return;
    };
    if cwd.eq_ignore_ascii_case(&target) {
        return;
    }

    for fname in ["config.json", "memory.json"] {
        let src = cwd.join(fname);
        let dst = target.join(fname);
        if src.is_file() && !dst.exists() {
            let _ = fs::copy(&src, &dst);
        }
    }

    for folder in ["meetings", "plugins"] {
        let src = cwd.join(folder);
        let dst = target.join(folder);
        if src.is_dir() && dir_is_empty(&dst) {
            let _ = copy_dir_recursive(&src, &dst);
        }
    }
}

fn dir_is_empty(path: &Path) -> bool {
    if !path.exists() {
        return true;
    }
    fs::read_dir(path)
        .map(|mut it| it.next().is_none())
        .unwrap_or(true)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else if !to.exists() {
            // Atomic copy via temp file so concurrent launches can never corrupt large model files
            let tmp = to.with_extension(format!("mig.{}.tmp", std::process::id()));
            fs::copy(&from, &tmp)?;
            if fs::rename(&tmp, &to).is_err() {
                let _ = fs::remove_file(&tmp);
            }
        }
    }
    Ok(())
}

trait PathEqIgnoreCase {
    fn eq_ignore_ascii_case(&self, other: &Path) -> bool;
}

impl PathEqIgnoreCase for PathBuf {
    fn eq_ignore_ascii_case(&self, other: &Path) -> bool {
        self.to_string_lossy()
            .eq_ignore_ascii_case(&other.to_string_lossy())
    }
}

//! Built-In One-Click Auto-Updater via GitHub Releases (`ricauts/waffle`).
//!
//! Checks `https://api.github.com/repos/ricauts/waffle/releases/latest`, compares semver against
//! `CARGO_PKG_VERSION`, downloads the new `waffle-windows-x64.exe`, performs an atomic Windows
//! rename-in-place (`waffle.exe` -> `waffle.exe.old`, new -> `waffle.exe`), relaunches, and exits!

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::time::Duration;

pub const GITHUB_REPO: &str = "ricauts/waffle";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
    pub download_url: Option<String>,
    pub release_notes: String,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    body: Option<String>,
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

pub async fn check_for_updates() -> Result<UpdateInfo> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent(format!("Waffle/{}", CURRENT_VERSION))
        .build()?;

    let url = format!("https://api.github.com/repos/{}/releases/latest", GITHUB_REPO);
    let resp = client.get(&url).send().await?;
    if resp.status().as_u16() == 404 {
        return Ok(UpdateInfo {
            current_version: CURRENT_VERSION.to_string(),
            latest_version: CURRENT_VERSION.to_string(),
            update_available: false,
            release_url: format!("https://github.com/{}/releases", GITHUB_REPO),
            download_url: None,
            release_notes: "You are on the latest build.".into(),
        });
    }
    let rel: GhRelease = resp.error_for_status()?.json().await?;
    let latest = rel.tag_name.trim_start_matches('v').to_string();
    let available = is_newer_version(&latest, CURRENT_VERSION);

    let download_url = rel
        .assets
        .iter()
        .find(|a| {
            let n = a.name.to_ascii_lowercase();
            n.ends_with(".exe") && (n.contains("waffle") || n.contains("x64"))
        })
        .map(|a| a.browser_download_url.clone());

    Ok(UpdateInfo {
        current_version: CURRENT_VERSION.to_string(),
        latest_version: latest,
        update_available: available,
        release_url: rel.html_url,
        download_url,
        release_notes: rel.body.unwrap_or_default().chars().take(600).collect(),
    })
}

/// Download the updated executable, swap it into place safely on Windows, and spawn the new binary.
pub async fn download_and_install_update(download_url: &str) -> Result<()> {
    let current_exe = std::env::current_exe()?;
    let new_exe = current_exe.with_extension("exe.new");
    let old_exe = current_exe.with_extension("exe.old");

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(120))
        .user_agent(format!("Waffle/{}", CURRENT_VERSION))
        .build()?;

    let mut resp = client.get(download_url).send().await?.error_for_status()?;
    let mut file = std::fs::File::create(&new_exe)?;
    while let Some(chunk) = resp.chunk().await? {
        file.write_all(&chunk)?;
    }
    file.flush()?;
    drop(file);

    // Verify PE magic header (`MZ`) before swapping
    let magic = std::fs::read(&new_exe)?;
    if magic.len() < 1024 * 512 || &magic[0..2] != b"MZ" {
        let _ = std::fs::remove_file(&new_exe);
        return Err(anyhow!("Downloaded update file is not a valid Windows executable"));
    }

    // Atomic Windows self-swap: Windows lets a running `.exe` be renamed while locked!
    if old_exe.exists() {
        let _ = std::fs::remove_file(&old_exe);
    }
    std::fs::rename(&current_exe, &old_exe)?;
    if let Err(e) = std::fs::rename(&new_exe, &current_exe) {
        let _ = std::fs::rename(&old_exe, &current_exe);
        return Err(anyhow!("Failed to replace executable: {}", e));
    }

    // Spawn updated version cleanly
    let _ = std::process::Command::new(&current_exe).spawn()?;
    Ok(())
}

pub fn is_newer_version(latest: &str, current: &str) -> bool {
    let parse = |s: &str| -> (u32, u32, u32) {
        let parts: Vec<u32> = s
            .trim_start_matches('v')
            .split('.')
            .filter_map(|p| p.split('-').next()?.parse::<u32>().ok())
            .collect();
        (
            parts.first().copied().unwrap_or(0),
            parts.get(1).copied().unwrap_or(0),
            parts.get(2).copied().unwrap_or(0),
        )
    };
    parse(latest) > parse(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_versions_correctly() {
        assert!(is_newer_version("0.7.0", "0.6.0"));
        assert!(is_newer_version("1.0.0", "0.9.9"));
        assert!(!is_newer_version("0.6.0", "0.6.0"));
        assert!(!is_newer_version("0.5.9", "0.6.0"));
    }
}

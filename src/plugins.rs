//! Downloadable Local AI Plugin Manager (inspired by Yogurt's `catalog.ts` + `downloader.ts`,
//! improved to keep Waffle a tiny ~10 MB native `.exe` while letting users download optional
//! local Whisper & llama.cpp engines/models on demand with live progress bars).

use anyhow::{anyhow, Result};
use serde::Deserialize;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc as std_mpsc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginCategory {
    LocalSpeechEngine,
    LocalSpeechModel,
    LocalLlmEngine,
    LocalLlmModel,
}

impl PluginCategory {
    pub fn label(&self) -> &'static str {
        match self {
            PluginCategory::LocalSpeechEngine => "Local Speech Runtime",
            PluginCategory::LocalSpeechModel => "Local Whisper Model",
            PluginCategory::LocalLlmEngine => "Local AI Runtime",
            PluginCategory::LocalLlmModel => "Local Summary Model (GGUF)",
        }
    }
}

#[derive(Debug, Clone)]
pub enum PluginSource {
    /// Dynamically resolve the latest GitHub release zip matching `asset_match` (never goes stale!).
    GitHubReleaseZip {
        repo: &'static str,
        asset_match: &'static str,
    },
    /// Direct file download (e.g. HuggingFace GGML / GGUF model).
    DirectFile { url: &'static str },
}

#[derive(Debug, Clone)]
pub struct PluginSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub category: PluginCategory,
    pub size_label: &'static str,
    pub description: &'static str,
    pub install_rel_path: &'static str, // file or directory under `plugins/`
    pub verify_rel_file: &'static str,  // file whose existence confirms installed
    pub source: PluginSource,
}

#[derive(Debug, Clone)]
pub enum DownloadUpdate {
    Progress {
        plugin_id: String,
        downloaded_bytes: u64,
        total_bytes: Option<u64>,
        stage: String,
    },
    Finished {
        plugin_id: String,
        message: String,
    },
    Failed {
        plugin_id: String,
        error: String,
    },
}

pub fn plugins_root() -> PathBuf {
    crate::paths::plugins_dir()
}

pub fn plugin_catalog() -> Vec<PluginSpec> {
    vec![
        // 1. Local Speech-to-Text Engine (whisper.cpp Windows x64)
        PluginSpec {
            id: "whisper-cpp-engine",
            name: "whisper.cpp Runtime (Windows x64)",
            category: PluginCategory::LocalSpeechEngine,
            size_label: "~18 MB",
            description: "Official prebuilt whisper-cli.exe for 100% offline CPU speech-to-text. Pair with any Whisper model below.",
            install_rel_path: "whisper-cpp",
            verify_rel_file: "whisper-cpp/whisper-cli.exe",
            source: PluginSource::GitHubReleaseZip {
                repo: "ggml-org/whisper.cpp",
                asset_match: "whisper-bin-x64.zip",
            },
        },
        // 2. Local Whisper Models (HuggingFace GGML)
        PluginSpec {
            id: "whisper-tiny-en",
            name: "Whisper Tiny (English)",
            category: PluginCategory::LocalSpeechModel,
            size_label: "75 MB",
            description: "Ultra-fast local transcription on any laptop CPU. Best for instant offline notes.",
            install_rel_path: "models/ggml-tiny.en.bin",
            verify_rel_file: "models/ggml-tiny.en.bin",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.en.bin",
            },
        },
        PluginSpec {
            id: "whisper-base-en",
            name: "Whisper Base (English · Recommended)",
            category: PluginCategory::LocalSpeechModel,
            size_label: "142 MB",
            description: "Sweet spot of speed and accuracy for real-time local CPU transcription.",
            install_rel_path: "models/ggml-base.en.bin",
            verify_rel_file: "models/ggml-base.en.bin",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin",
            },
        },
        PluginSpec {
            id: "whisper-small-en",
            name: "Whisper Small (English)",
            category: PluginCategory::LocalSpeechModel,
            size_label: "466 MB",
            description: "Higher accuracy for technical terms and accents on modern multi-core CPUs.",
            install_rel_path: "models/ggml-small.en.bin",
            verify_rel_file: "models/ggml-small.en.bin",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.en.bin",
            },
        },
        PluginSpec {
            id: "whisper-turbo-q5",
            name: "Whisper Large v3 Turbo (Q5 · 99 Languages)",
            category: PluginCategory::LocalSpeechModel,
            size_label: "547 MB",
            description: "State-of-the-art quantized Whisper Large v3 Turbo supporting 99 languages locally.",
            install_rel_path: "models/ggml-large-v3-turbo-q5_0.bin",
            verify_rel_file: "models/ggml-large-v3-turbo-q5_0.bin",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin",
            },
        },
        // 3. Local LLM Summary Runtime (llama.cpp Windows CPU x64)
        PluginSpec {
            id: "llama-cpp-engine",
            name: "llama.cpp Runtime (Windows CPU x64)",
            category: PluginCategory::LocalLlmEngine,
            size_label: "~32 MB",
            description: "Official prebuilt llama-cli.exe for 100% offline meeting summaries, Q&A, and memory extraction.",
            install_rel_path: "llama-cpp",
            verify_rel_file: "llama-cpp/llama-cli.exe",
            source: PluginSource::GitHubReleaseZip {
                repo: "ggml-org/llama.cpp",
                asset_match: "bin-win-cpu-x64.zip",
            },
        },
        // 4. Local LLM GGUF Models
        PluginSpec {
            id: "qwen-1.5b-gguf",
            name: "Qwen 2.5 1.5B Instruct (Q4_K_M · Fast)",
            category: PluginCategory::LocalLlmModel,
            size_label: "1.0 GB",
            description: "Fast, low-RAM open-weight model for crisp offline meeting summaries and action items.",
            install_rel_path: "models/Qwen2.5-1.5B-Instruct-Q4_K_M.gguf",
            verify_rel_file: "models/Qwen2.5-1.5B-Instruct-Q4_K_M.gguf",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/main/qwen2.5-1.5b-instruct-q4_k_m.gguf",
            },
        },
        PluginSpec {
            id: "qwen-3b-gguf",
            name: "Qwen 2.5 3B Instruct (Q4_K_M · Smart)",
            category: PluginCategory::LocalLlmModel,
            size_label: "1.9 GB",
            description: "Richer synthesis, cross-meeting Q&A, and accurate structured memory extraction offline.",
            install_rel_path: "models/Qwen2.5-3B-Instruct-Q4_K_M.gguf",
            verify_rel_file: "models/Qwen2.5-3B-Instruct-Q4_K_M.gguf",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/Qwen/Qwen2.5-3B-Instruct-GGUF/resolve/main/qwen2.5-3b-instruct-q4_k_m.gguf",
            },
        },
    ]
}

pub fn is_plugin_installed(spec: &PluginSpec) -> bool {
    let target = plugins_root().join(spec.verify_rel_file);
    if target.exists() {
        return true;
    }
    // Zip archives sometimes nest files under a subfolder (e.g. `Release/whisper-cli.exe`)
    if matches!(
        spec.category,
        PluginCategory::LocalSpeechEngine | PluginCategory::LocalLlmEngine
    ) {
        let dir = plugins_root().join(spec.install_rel_path);
        let exe_name = Path::new(spec.verify_rel_file)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        return find_file_recursive(&dir, exe_name).is_some();
    }
    false
}

pub fn find_whisper_cli_exe() -> Option<PathBuf> {
    let dir = plugins_root().join("whisper-cpp");
    find_file_recursive(&dir, "whisper-cli.exe")
        .or_else(|| find_file_recursive(&dir, "main.exe"))
        .or_else(|| which_in_path("whisper-cli"))
}

pub fn find_llama_cli_exe() -> Option<PathBuf> {
    let dir = plugins_root().join("llama-cpp");
    find_file_recursive(&dir, "llama-cli.exe").or_else(|| which_in_path("llama-cli"))
}

pub fn local_model_path(filename: &str) -> PathBuf {
    plugins_root().join("models").join(filename)
}

pub fn delete_plugin(spec: &PluginSpec) -> Result<()> {
    let path = plugins_root().join(spec.install_rel_path);
    if path.is_dir() {
        fs::remove_dir_all(path)?;
    } else if path.is_file() {
        fs::remove_file(path)?;
    }
    Ok(())
}

/// Download & install a plugin asynchronously with live byte progress updates.
pub fn spawn_plugin_download(
    rt: &tokio::runtime::Runtime,
    spec: PluginSpec,
    tx: std_mpsc::Sender<DownloadUpdate>,
) {
    rt.spawn(async move {
        let id = spec.id.to_string();
        let res = download_and_install_plugin(&spec, &tx).await;
        match res {
            Ok(msg) => {
                let _ = tx.send(DownloadUpdate::Finished {
                    plugin_id: id,
                    message: msg,
                });
            }
            Err(e) => {
                let _ = tx.send(DownloadUpdate::Failed {
                    plugin_id: id,
                    error: e.to_string(),
                });
            }
        }
    });
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

async fn resolve_github_asset_url(
    client: &reqwest::Client,
    repo: &str,
    asset_match: &str,
) -> Result<(String, String)> {
    let api_url = format!("https://api.github.com/repos/{}/releases?per_page=10", repo);
    let releases: Vec<GhRelease> = client
        .get(&api_url)
        .header("User-Agent", "Waffle-Plugin-Manager/0.3")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let needle = asset_match.to_ascii_lowercase();
    for rel in releases {
        for asset in rel.assets {
            if asset.name.to_ascii_lowercase().contains(&needle) {
                return Ok((asset.browser_download_url, format!("{} ({})", asset.name, rel.tag_name)));
            }
        }
    }
    Err(anyhow!(
        "No release asset matching '{}' found on {}",
        asset_match,
        repo
    ))
}

async fn download_and_install_plugin(
    spec: &PluginSpec,
    tx: &std_mpsc::Sender<DownloadUpdate>,
) -> Result<String> {
    let client = reqwest::Client::builder()
        .user_agent("Waffle-Plugin-Manager/0.3")
        .build()?;

    let (download_url, label, is_zip) = match &spec.source {
        PluginSource::GitHubReleaseZip { repo, asset_match } => {
            let _ = tx.send(DownloadUpdate::Progress {
                plugin_id: spec.id.to_string(),
                downloaded_bytes: 0,
                total_bytes: None,
                stage: format!("Resolving latest release from {}...", repo),
            });
            let (url, lbl) = resolve_github_asset_url(&client, repo, asset_match).await?;
            (url, lbl, true)
        }
        PluginSource::DirectFile { url } => (url.to_string(), spec.name.to_string(), false),
    };

    let mut resp = client.get(&download_url).send().await?.error_for_status()?;
    let total_bytes = resp.content_length();

    let dest_root = plugins_root();
    fs::create_dir_all(&dest_root)?;

    let temp_path = if is_zip {
        dest_root.join(format!("{}.tmp.zip", spec.id))
    } else {
        let final_file = dest_root.join(spec.install_rel_path);
        if let Some(parent) = final_file.parent() {
            fs::create_dir_all(parent)?;
        }
        dest_root.join(format!("{}.part", spec.id))
    };

    let mut file = fs::File::create(&temp_path)?;
    let mut downloaded: u64 = 0;
    let mut last_report: u64 = 0;

    while let Some(bytes) = resp.chunk().await? {
        file.write_all(&bytes)?;
        downloaded += bytes.len() as u64;
        if downloaded.saturating_sub(last_report) >= 256 * 1024 {
            last_report = downloaded;
            let _ = tx.send(DownloadUpdate::Progress {
                plugin_id: spec.id.to_string(),
                downloaded_bytes: downloaded,
                total_bytes,
                stage: format!("Downloading {}...", label),
            });
        }
    }
    file.flush()?;
    drop(file);

    if is_zip {
        let _ = tx.send(DownloadUpdate::Progress {
            plugin_id: spec.id.to_string(),
            downloaded_bytes: downloaded,
            total_bytes,
            stage: "Extracting plugin archive...".into(),
        });
        let extract_dir = dest_root.join(spec.install_rel_path);
        fs::create_dir_all(&extract_dir)?;
        extract_zip_archive(&temp_path, &extract_dir)?;
        let _ = fs::remove_file(&temp_path);
    } else {
        let final_file = dest_root.join(spec.install_rel_path);
        if final_file.exists() {
            let _ = fs::remove_file(&final_file);
        }
        fs::rename(&temp_path, &final_file)?;
    }

    Ok(format!("Installed {} cleanly.", spec.name))
}

fn extract_zip_archive(zip_path: &Path, dest_dir: &Path) -> Result<()> {
    let f = fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(f)?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let Some(rel_path) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let out_path = dest_dir.join(rel_path);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut outfile = fs::File::create(&out_path)?;
            std::io::copy(&mut entry, &mut outfile)?;
        }
    }
    Ok(())
}

fn find_file_recursive(dir: &Path, target_lower: &str) -> Option<PathBuf> {
    if !dir.exists() {
        return None;
    }
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                if name.eq_ignore_ascii_case(target_lower) {
                    return Some(path);
                }
            }
        } else if path.is_dir() {
            if let Some(found) = find_file_recursive(&path, target_lower) {
                return Some(found);
            }
        }
    }
    None
}

pub fn which_in_path(cmd: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    let candidates = if cfg!(windows) {
        vec![format!("{}.exe", cmd), format!("{}.cmd", cmd), cmd.to_string()]
    } else {
        vec![cmd.to_string()]
    };
    for dir in std::env::split_paths(&path_var) {
        for cand in &candidates {
            let full = dir.join(cand);
            if full.is_file() {
                return Some(full);
            }
        }
    }
    None
}

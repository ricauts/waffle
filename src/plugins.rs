//! Downloadable Local AI Plugin Manager (inspired by Yogurt's `catalog.ts` + `downloader.ts`,
//! improved to keep Waffle a tiny ~10 MB native `.exe` while letting users download optional
//! local Whisper & llama.cpp engines/models on demand with live progress bars).

use anyhow::{anyhow, Result};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc as std_mpsc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginCategory {
    LocalSpeechEngine,
    LocalSpeechModel,
    LocalVoiceModel,
    LocalLlmEngine,
    LocalLlmModel,
}

impl PluginCategory {
    pub fn label(&self) -> &'static str {
        match self {
            PluginCategory::LocalSpeechEngine => "Local Speech Runtime",
            PluginCategory::LocalSpeechModel => "Local Speech Model",
            PluginCategory::LocalVoiceModel => "Local Voice Model",
            PluginCategory::LocalLlmEngine => "Local AI Runtime",
            PluginCategory::LocalLlmModel => "Local Summary Model (GGUF)",
        }
    }
}

#[derive(Debug, Clone)]
pub enum PluginSource {
    /// Zip archive. Engines are fixed to a version Waffle was tried with: their options change over time.
    Zip { url: &'static str },
    /// Direct file download (e.g. HuggingFace GGML / GGUF model).
    DirectFile { url: &'static str },
    /// Archive unpacked with the tar.exe that comes with Windows.
    TarGz { url: &'static str },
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
            source: PluginSource::Zip {
                url: "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip",
            },
        },
        PluginSpec {
            id: "transcribe-cpp-engine",
            name: "Speech engine (transcribe.cpp)",
            category: PluginCategory::LocalSpeechEngine,
            size_label: "18 MB",
            description: "",
            install_rel_path: "transcribe-cpp",
            verify_rel_file: "transcribe-cpp/transcribe.dll",
            // Fixed version: transcribe::engine is written against its exact interface.
            source: PluginSource::TarGz {
                url: "https://github.com/handy-computer/transcribe.cpp/releases/download/v0.6.0/transcribe-native-0.6.0-windows-x86_64-cpu-vulkan.tar.gz",
            },
        },
        // Speech models for transcribe.cpp. Facts about each one are in speech_models.rs.
        PluginSpec {
            id: "cohere-nano",
            name: "Cohere Transcribe 2 Nano",
            category: PluginCategory::LocalSpeechModel,
            size_label: "528 MB",
            description: "",
            install_rel_path: "models/speech/cohere-transcribe-2.0-nano-Q8_0.gguf",
            verify_rel_file: "models/speech/cohere-transcribe-2.0-nano-Q8_0.gguf",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/handy-computer/cohere-transcribe-2.0-nano-gguf/resolve/main/cohere-transcribe-2.0-nano-Q8_0.gguf",
            },
        },
        PluginSpec {
            id: "parakeet-ultra",
            name: "Parakeet Ultra",
            category: PluginCategory::LocalSpeechModel,
            size_label: "486 MB",
            description: "",
            install_rel_path: "models/speech/parakeet-ultra-Q4_K_M.gguf",
            verify_rel_file: "models/speech/parakeet-ultra-Q4_K_M.gguf",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/handy-computer/parakeet-ultra-gguf/resolve/main/parakeet-ultra-Q4_K_M.gguf",
            },
        },
        PluginSpec {
            id: "qwen-asr-small",
            name: "Qwen3-ASR 0.6B",
            category: PluginCategory::LocalSpeechModel,
            size_label: "850 MB",
            description: "",
            install_rel_path: "models/speech/Qwen3-ASR-0.6B-Q8_0.gguf",
            verify_rel_file: "models/speech/Qwen3-ASR-0.6B-Q8_0.gguf",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/handy-computer/Qwen3-ASR-0.6B-gguf/resolve/main/Qwen3-ASR-0.6B-Q8_0.gguf",
            },
        },
        PluginSpec {
            id: "whisper-turbo-gguf",
            name: "Whisper Large v3 Turbo",
            category: PluginCategory::LocalSpeechModel,
            size_label: "620 MB",
            description: "",
            install_rel_path: "models/speech/whisper-large-v3-turbo-Q5_K_M.gguf",
            verify_rel_file: "models/speech/whisper-large-v3-turbo-Q5_K_M.gguf",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/handy-computer/whisper-large-v3-turbo-gguf/resolve/main/whisper-large-v3-turbo-Q5_K_M.gguf",
            },
        },
        PluginSpec {
            id: "cohere-2",
            name: "Cohere Transcribe 2",
            category: PluginCategory::LocalSpeechModel,
            size_label: "1.4 GB",
            description: "",
            install_rel_path: "models/speech/cohere-transcribe-2.0-Q4_K_M.gguf",
            verify_rel_file: "models/speech/cohere-transcribe-2.0-Q4_K_M.gguf",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/handy-computer/cohere-transcribe-2.0-gguf/resolve/main/cohere-transcribe-2.0-Q4_K_M.gguf",
            },
        },
        PluginSpec {
            id: "qwen-asr",
            name: "Qwen3-ASR 1.7B",
            category: PluginCategory::LocalSpeechModel,
            size_label: "1.3 GB",
            description: "",
            install_rel_path: "models/speech/Qwen3-ASR-1.7B-Q4_K_M.gguf",
            verify_rel_file: "models/speech/Qwen3-ASR-1.7B-Q4_K_M.gguf",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/handy-computer/Qwen3-ASR-1.7B-gguf/resolve/main/Qwen3-ASR-1.7B-Q4_K_M.gguf",
            },
        },
        PluginSpec {
            id: "whisper-large-gguf",
            name: "Whisper Large v3",
            category: PluginCategory::LocalSpeechModel,
            size_label: "1.2 GB",
            description: "",
            install_rel_path: "models/speech/whisper-large-v3-Q5_K_M.gguf",
            verify_rel_file: "models/speech/whisper-large-v3-Q5_K_M.gguf",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/handy-computer/whisper-large-v3-gguf/resolve/main/whisper-large-v3-Q5_K_M.gguf",
            },
        },
        // Tells voices apart; see speakers.rs. Runs on the speech engine above.
        PluginSpec {
            id: crate::speakers::MODEL_ID,
            name: "Voice separation",
            category: PluginCategory::LocalVoiceModel,
            size_label: "109 MB",
            description: "",
            install_rel_path: crate::speakers::MODEL_FILE,
            verify_rel_file: crate::speakers::MODEL_FILE,
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/handy-computer/Nemotron-3-Diarization-gguf/resolve/main/Nemotron-3-Diarization-Q8_0.gguf",
            },
        },
        // Recognises people by voice; see voiceprint.rs. Downloaded only if that is turned on.
        PluginSpec {
            id: crate::voiceprint::MODEL_ID,
            name: "Voice memory",
            category: PluginCategory::LocalVoiceModel,
            size_label: "30 MB",
            description: "",
            install_rel_path: crate::voiceprint::MODEL_FILE,
            verify_rel_file: crate::voiceprint::MODEL_FILE,
            source: PluginSource::DirectFile {
                url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-recongition-models/3dspeaker_speech_campplus_sv_en_voxceleb_16k.onnx",
            },
        },
        // 2. Local Whisper Models (HuggingFace GGML)
        PluginSpec {
            id: "whisper-base-multi",
            name: "Whisper Base (Multilingual · 99 Languages · Recommended)",
            category: PluginCategory::LocalSpeechModel,
            size_label: "148 MB",
            description: "Auto-detects Spanish, English, French, Portuguese & 99 languages locally on CPU.",
            install_rel_path: "models/ggml-base.bin",
            verify_rel_file: "models/ggml-base.bin",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin",
            },
        },
        PluginSpec {
            id: "whisper-tiny-multi",
            name: "Whisper Tiny (Multilingual · 99 Languages)",
            category: PluginCategory::LocalSpeechModel,
            size_label: "78 MB",
            description: "Fastest multilingual model. Makes more mistakes, so best for older computers.",
            install_rel_path: "models/ggml-tiny.bin",
            verify_rel_file: "models/ggml-tiny.bin",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin",
            },
        },
        PluginSpec {
            id: "whisper-small-multi",
            name: "Whisper Small (Multilingual · 99 Languages)",
            category: PluginCategory::LocalSpeechModel,
            size_label: "488 MB",
            description: "High-accuracy local multilingual model for Spanish, English & mixed-language calls.",
            install_rel_path: "models/ggml-small.bin",
            verify_rel_file: "models/ggml-small.bin",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin",
            },
        },
        PluginSpec {
            id: "whisper-turbo-q5",
            name: "Whisper Large v3 Turbo (Q5 · 99 Languages · Best)",
            category: PluginCategory::LocalSpeechModel,
            size_label: "574 MB",
            description: "State-of-the-art quantized Whisper Large v3 Turbo supporting 99 languages locally.",
            install_rel_path: "models/ggml-large-v3-turbo-q5_0.bin",
            verify_rel_file: "models/ggml-large-v3-turbo-q5_0.bin",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin",
            },
        },
        PluginSpec {
            id: "whisper-base-en",
            name: "Whisper Base (English-Only)",
            category: PluginCategory::LocalSpeechModel,
            size_label: "148 MB",
            description: "English-only model. Does not support Spanish or auto-language detection.",
            install_rel_path: "models/ggml-base.en.bin",
            verify_rel_file: "models/ggml-base.en.bin",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin",
            },
        },
        PluginSpec {
            id: "whisper-tiny-en",
            name: "Whisper Tiny (English-Only)",
            category: PluginCategory::LocalSpeechModel,
            size_label: "78 MB",
            description: "Ultra-fast English-only model. Does not support Spanish or other languages.",
            install_rel_path: "models/ggml-tiny.en.bin",
            verify_rel_file: "models/ggml-tiny.en.bin",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.en.bin",
            },
        },
        PluginSpec {
            id: "whisper-small-en",
            name: "Whisper Small (English-Only)",
            category: PluginCategory::LocalSpeechModel,
            size_label: "488 MB",
            description: "English-only model for technical English terms. Does not support other languages.",
            install_rel_path: "models/ggml-small.en.bin",
            verify_rel_file: "models/ggml-small.en.bin",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.en.bin",
            },
        },
        // 3. Local LLM Summary Runtime (llama.cpp Windows CPU x64)
        PluginSpec {
            id: "llama-cpp-engine",
            name: "llama.cpp",
            category: PluginCategory::LocalLlmEngine,
            size_label: "27 MB",
            description: "Runs the offline AI models.",
            install_rel_path: "llama-cpp",
            verify_rel_file: "llama-cpp/llama-server.exe",
            source: PluginSource::Zip {
                url: "https://github.com/ggml-org/llama.cpp/releases/download/b13368/llama-b13368-bin-win-cpu-x64.zip",
            },
        },
        // 4. Local LLM GGUF Models
        PluginSpec {
            id: "gemma-4-e2b-gguf",
            name: "Gemma 4 E2B (recommended)",
            category: PluginCategory::LocalLlmModel,
            size_label: "2.8 GB",
            description: "Best offline summaries of the small models tried.",
            install_rel_path: "models/gemma-4-E2B-it-Q4_0.gguf",
            verify_rel_file: "models/gemma-4-E2B-it-Q4_0.gguf",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/ggml-org/gemma-4-E2B-it-GGUF/resolve/main/gemma-4-E2B-it-Q4_0.gguf",
            },
        },
        PluginSpec {
            id: "qwen-3.5-2b-gguf",
            name: "Qwen 3.5 2B (smaller)",
            category: PluginCategory::LocalLlmModel,
            size_label: "1.3 GB",
            description: "Half the size and memory. Mixes up details more often.",
            install_rel_path: "models/Qwen3.5-2B-Q4_K_M.gguf",
            verify_rel_file: "models/Qwen3.5-2B-Q4_K_M.gguf",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/unsloth/Qwen3.5-2B-GGUF/resolve/main/Qwen3.5-2B-Q4_K_M.gguf",
            },
        },
        // Offered before; shown only to people who still have them.
        PluginSpec {
            id: "qwen-1.5b-gguf",
            name: "Qwen 2.5 1.5B (older)",
            category: PluginCategory::LocalLlmModel,
            size_label: "1.0 GB",
            description: "",
            install_rel_path: "models/Qwen2.5-1.5B-Instruct-Q4_K_M.gguf",
            verify_rel_file: "models/Qwen2.5-1.5B-Instruct-Q4_K_M.gguf",
            source: PluginSource::DirectFile {
                url: "https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/main/qwen2.5-1.5b-instruct-q4_k_m.gguf",
            },
        },
        PluginSpec {
            id: "qwen-3b-gguf",
            name: "Qwen 2.5 3B (older)",
            category: PluginCategory::LocalLlmModel,
            size_label: "1.9 GB",
            description: "",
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

/// `transcribe.dll`, the engine behind the GGUF speech models.
pub fn find_speech_engine() -> Option<PathBuf> {
    find_file_recursive(&plugins_root().join("transcribe-cpp"), "transcribe.dll")
}

pub fn find_llama_server() -> Option<PathBuf> {
    let dir = plugins_root().join("llama-cpp");
    find_file_recursive(&dir, "llama-server.exe").or_else(|| which_in_path("llama-server"))
}

pub fn local_model_path(filename: &str) -> PathBuf {
    let speech = plugins_root().join(crate::speech_models::SPEECH_DIR).join(filename);
    if speech.exists() {
        return speech;
    }
    plugins_root().join("models").join(filename)
}

pub fn delete_plugin(spec: &PluginSpec) -> Result<()> {
    crate::transcribe::engine::stop(); // Windows cannot delete a model that is loaded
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
                for leftover in ["part", "tmp.zip"] {
                    let _ = fs::remove_file(plugins_root().join(format!("{id}.{leftover}")));
                }
                let _ = tx.send(DownloadUpdate::Failed {
                    plugin_id: id,
                    error: match e.downcast::<reqwest::Error>() {
                        Ok(web) => web.without_url().to_string(),
                        Err(other) => other.to_string(),
                    },
                });
            }
        }
    });
}

async fn download_and_install_plugin(
    spec: &PluginSpec,
    tx: &std_mpsc::Sender<DownloadUpdate>,
) -> Result<String> {
    let client = reqwest::Client::builder()
        .user_agent("Waffle-Plugin-Manager/0.3")
        .connect_timeout(std::time::Duration::from_secs(15))
        .read_timeout(std::time::Duration::from_secs(30)) // a stalled download must fail, not hang
        .build()?;

    let (download_url, label, is_archive) = match &spec.source {
        PluginSource::Zip { url } => (url.to_string(), spec.name.to_string(), true),
        PluginSource::DirectFile { url } => (url.to_string(), spec.name.to_string(), false),
        PluginSource::TarGz { url } => (url.to_string(), spec.name.to_string(), true),
    };

    let mut resp = client.get(&download_url).send().await?.error_for_status()?;
    let total_bytes = resp.content_length();

    let dest_root = plugins_root();
    fs::create_dir_all(&dest_root)?;

    let temp_path = if is_archive {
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

    if is_archive {
        let _ = tx.send(DownloadUpdate::Progress {
            plugin_id: spec.id.to_string(),
            downloaded_bytes: downloaded,
            total_bytes,
            stage: "Extracting plugin archive...".into(),
        });
        let extract_dir = dest_root.join(spec.install_rel_path);
        fs::create_dir_all(&extract_dir)?;
        let extracted = match spec.source {
            PluginSource::TarGz { .. } => extract_tar_archive(&temp_path, &extract_dir),
            _ => extract_zip_archive(&temp_path, &extract_dir),
        };
        if extracted.is_err() {
            let _ = fs::remove_dir_all(&extract_dir); // half an engine would look installed
        }
        extracted?;
        let _ = fs::remove_file(&temp_path);
    } else {
        let final_file = dest_root.join(spec.install_rel_path);
        if final_file.exists() {
            let _ = fs::remove_file(&final_file);
        }
        fs::rename(&temp_path, &final_file)?;
    }

    Ok(format!("{} is ready.", spec.name))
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

fn extract_tar_archive(archive: &Path, dest_dir: &Path) -> Result<()> {
    let tar = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_default().join("System32/tar.exe");
    let mut cmd = std::process::Command::new(tar);
    cmd.arg("-xzf").arg(archive).arg("-C").arg(dest_dir);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    if cmd.status()?.success() {
        Ok(())
    } else {
        Err(anyhow!("the downloaded archive could not be unpacked"))
    }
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
    // Installers extend PATH only for programs started afterwards, so also look where they put the AI CLIs.
    let install_dirs = [
        ("USERPROFILE", ".local/bin"),
        ("APPDATA", "npm"),
        ("LOCALAPPDATA", "Programs/OpenAI/Codex/bin"),
        ("LOCALAPPDATA", "agy/bin"),
    ]
    .into_iter()
    .filter_map(|(var, sub)| Some(PathBuf::from(std::env::var_os(var)?).join(sub)));
    let dirs: Vec<PathBuf> = std::env::split_paths(&path_var).chain(install_dirs).collect();
    // A real program before a .cmd script wherever it is: scripts start slower and mangle long arguments.
    candidates.iter().flat_map(|cand| dirs.iter().map(move |dir| dir.join(cand))).find(|full| full.is_file())
}

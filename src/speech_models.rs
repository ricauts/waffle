//! The speech models Waffle offers: what each one is good at, which one suits a person's languages,
//! how fast it runs on this computer, and the search for more on Hugging Face.

use crate::plugins::{PluginCategory, PluginSource, PluginSpec};
use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Instant;

pub const SPEECH_DIR: &str = "models/speech";

/// Facts shown next to a model. Speed and memory were measured on the laptop described in
/// BENCHMARKS.md, running on the processor.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct SpeechInfo {
    #[serde(skip)]
    pub id: &'static str,
    pub title: &'static str,
    pub maker: &'static str,
    pub license: &'static str,
    /// ISO 639 codes.
    pub languages: &'static [&'static str],
    /// Milliseconds to transcribe a 12-second phrase.
    pub phrase_ms: u32,
    pub memory_mb: u32,
    /// Wrong words per hundred, by language.
    pub errors: &'static [(&'static str, f64)],
}

const COHERE: &[&str] = &["ar", "de", "el", "en", "es", "fr", "it", "ja", "ko", "nl", "pl", "pt", "vi", "zh"];
const PARAKEET: &[&str] = &[
    "bg", "cs", "da", "de", "el", "en", "es", "et", "fi", "fr", "hr", "hu", "it", "lt", "lv", "mt", "nl", "pl", "pt",
    "ro", "ru", "sk", "sl", "sv", "uk",
];
const QWEN: &[&str] = &[
    "ar", "cs", "da", "de", "el", "en", "es", "fa", "fi", "fil", "fr", "hi", "hu", "id", "it", "ja", "ko", "mk", "ms",
    "nl", "pl", "pt", "ro", "ru", "sv", "th", "tr", "vi", "yue", "zh",
];
const WHISPER: &[&str] = &[
    "af", "am", "ar", "as", "az", "ba", "be", "bg", "bn", "bo", "br", "bs", "ca", "cs", "cy", "da", "de", "el", "en",
    "es", "et", "eu", "fa", "fi", "fo", "fr", "gl", "gu", "ha", "haw", "he", "hi", "hr", "ht", "hu", "hy", "id", "is",
    "it", "ja", "jw", "ka", "kk", "km", "kn", "ko", "la", "lb", "ln", "lo", "lt", "lv", "mg", "mi", "mk", "ml", "mn",
    "mr", "ms", "mt", "my", "ne", "nl", "nn", "no", "oc", "pa", "pl", "ps", "pt", "ro", "ru", "sa", "sd", "si", "sk",
    "sl", "sn", "so", "sq", "sr", "su", "sv", "sw", "ta", "te", "tg", "th", "tk", "tl", "tr", "tt", "uk", "ur", "uz",
    "vi", "yi", "yo", "zh",
];

/// In order of preference: the first one that knows all of a person's languages is recommended.
pub const SPEECH_MODELS: &[SpeechInfo] = &[
    SpeechInfo {
        id: "cohere-nano",
        title: "Cohere Transcribe 2 Nano",
        maker: "Cohere",
        license: "Apache 2.0",
        languages: COHERE,
        phrase_ms: 430,
        memory_mb: 785,
        errors: &[("en", 5.1), ("es", 3.5), ("pt", 5.3), ("fr", 5.3)],
    },
    SpeechInfo {
        id: "parakeet-ultra",
        title: "Parakeet Ultra",
        maker: "Moondream and NVIDIA",
        license: "CC BY 4.0",
        languages: PARAKEET,
        phrase_ms: 370,
        memory_mb: 1011,
        errors: &[("en", 6.1), ("es", 3.2), ("pt", 4.6), ("fr", 4.6)],
    },
    SpeechInfo {
        id: "qwen-asr-small",
        title: "Qwen3-ASR 0.6B",
        maker: "Alibaba",
        license: "Apache 2.0",
        languages: QWEN,
        phrase_ms: 1229,
        memory_mb: 1422,
        errors: &[("en", 4.9), ("es", 5.4), ("pt", 7.8), ("fr", 8.3)],
    },
    SpeechInfo {
        id: "whisper-turbo-gguf",
        title: "Whisper Large v3 Turbo",
        maker: "OpenAI",
        license: "MIT",
        languages: WHISPER,
        phrase_ms: 3210,
        memory_mb: 769,
        errors: &[("en", 6.5), ("es", 4.4), ("pt", 6.9), ("fr", 7.1)],
    },
    SpeechInfo {
        id: "cohere-2",
        title: "Cohere Transcribe 2",
        maker: "Cohere",
        license: "Apache 2.0",
        languages: COHERE,
        phrase_ms: 1052,
        memory_mb: 1649,
        errors: &[("en", 3.1), ("es", 2.9), ("pt", 3.2), ("fr", 4.0)],
    },
    SpeechInfo {
        id: "qwen-asr",
        title: "Qwen3-ASR 1.7B",
        maker: "Alibaba",
        license: "Apache 2.0",
        languages: QWEN,
        phrase_ms: 1780,
        memory_mb: 1880,
        errors: &[("en", 4.2), ("es", 2.7), ("pt", 14.2), ("fr", 6.0)],
    },
    SpeechInfo {
        id: "whisper-large-gguf",
        title: "Whisper Large v3",
        maker: "OpenAI",
        license: "Apache 2.0",
        languages: WHISPER,
        phrase_ms: 4853,
        memory_mb: 1558,
        errors: &[("en", 4.4), ("es", 4.1), ("pt", 5.9), ("fr", 8.8)],
    },
];

pub fn speech_info(id: &str) -> Option<&'static SpeechInfo> {
    SPEECH_MODELS.iter().find(|m| m.id == id)
}

/// The lightest accurate model that knows every one of these languages.
pub fn recommended(spoken: &[String]) -> &'static SpeechInfo {
    SPEECH_MODELS
        .iter()
        .find(|m| spoken.iter().all(|l| m.languages.contains(&l.as_str())))
        .or_else(|| speech_info("whisper-turbo-gguf"))
        .unwrap_or(&SPEECH_MODELS[0])
}

/// The model that makes the fewest mistakes, when it knows every one of these languages. It is slower
/// and takes more memory, so it is suggested next to `recommended`, not instead of it.
pub fn recommended_accurate(spoken: &[String]) -> Option<&'static SpeechInfo> {
    speech_info("cohere-2").filter(|m| spoken.iter().all(|l| m.languages.contains(&l.as_str())))
}

/// The engine that runs a model file.
pub fn engine_id(model_file: &str) -> &'static str {
    if model_file.ends_with(".gguf") {
        "transcribe-cpp-engine"
    } else {
        "whisper-cpp-engine"
    }
}

// ---------------------------------------------------------------- Test on this computer

/// How a model did on this computer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeechTest {
    pub load_ms: u64,
    /// Time to transcribe the 11-second test clip.
    pub clip_ms: u64,
    pub memory_mb: u64,
    /// "CPU", or the name of a graphics backend.
    pub backend: String,
}

fn tests_file() -> std::path::PathBuf {
    crate::paths::app_data_dir().join("speech_tests.json")
}

pub fn load_tests() -> BTreeMap<String, SpeechTest> {
    std::fs::read_to_string(tests_file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save_tests(tests: &BTreeMap<String, SpeechTest>) {
    if let Ok(json) = serde_json::to_string(tests) {
        let _ = std::fs::write(tests_file(), json);
    }
}

/// Load the model and time it on a short clip (John F. Kennedy, 1961, public domain).
pub fn test_model(model_file: &str, use_gpu: bool) -> Result<SpeechTest> {
    let clip = crate::audio::codec::decode_mulaw(include_bytes!("../assets/speech-test.ulaw"));
    if !model_file.ends_with(".gguf") {
        let wav = crate::audio::codec::encode_wav_16k_mono(&clip)?;
        let started = Instant::now();
        let (text, memory_mb) = crate::transcribe::transcribe_with_local_whisper(&wav, model_file, "auto")?;
        check_heard(&text)?;
        // whisper-cli loads the model again for every phrase, so that time is part of the result.
        return Ok(SpeechTest { load_ms: 0, clip_ms: started.elapsed().as_millis() as u64, memory_mb, backend: "CPU".into() });
    }
    let started = Instant::now();
    let mut worker = crate::transcribe::engine::Worker::start(&crate::plugins::local_model_path(model_file), use_gpu)?;
    let load_ms = started.elapsed().as_millis() as u64;
    // The first run also prepares the graphics chip, so the second one is timed.
    worker.transcribe(&clip, "")?;
    let answer = worker.transcribe(&clip, "")?;
    if !answer.error.is_empty() {
        bail!("{}", answer.error);
    }
    check_heard(&answer.text)?;
    Ok(SpeechTest { load_ms, clip_ms: answer.ms, memory_mb: worker.peak_memory_mb(), backend: worker.ready.backend.clone() })
}

fn check_heard(text: &str) -> Result<()> {
    if text.to_lowercase().contains("country") {
        Ok(())
    } else {
        Err(anyhow!("the model did not understand the test clip"))
    }
}

// ---------------------------------------------------------------- Hugging Face

/// A model on Hugging Face that Waffle's engine can run.
#[derive(Debug, Clone, Serialize)]
pub struct HubModel {
    pub repo: String,
    pub downloads: u64,
    pub license: String,
    pub languages: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HubFile {
    pub file: String,
    pub size: u64,
}

#[derive(Deserialize)]
struct HubEntry {
    id: String,
    #[serde(default)]
    downloads: u64,
    #[serde(default)]
    tags: Vec<String>,
}

#[derive(Deserialize)]
struct TreeEntry {
    path: String,
    #[serde(default)]
    size: u64,
}

fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder().user_agent("Waffle").timeout(std::time::Duration::from_secs(20)).build()?)
}

/// `newest` sorts by date instead of downloads. Only models made for transcribe.cpp are listed.
pub async fn search_hub(query: &str, newest: bool) -> Result<Vec<HubModel>> {
    let url = format!(
        "https://huggingface.co/api/models?filter=transcribe.cpp&pipeline_tag=automatic-speech-recognition&direction=-1&limit=60&sort={}&search={}",
        if newest { "createdAt" } else { "downloads" },
        urlencoding::encode(query.trim())
    );
    let entries: Vec<HubEntry> = client()?.get(url).send().await?.error_for_status()?.json().await?;
    Ok(entries.into_iter().map(hub_model).collect())
}

fn hub_model(entry: HubEntry) -> HubModel {
    let license = entry.tags.iter().find_map(|t| t.strip_prefix("license:")).unwrap_or("").to_string();
    // Language tags are bare codes such as "es"; "asr" and "stt" look the same but are not languages.
    let languages = entry
        .tags
        .into_iter()
        .filter(|t| (2..=3).contains(&t.len()) && t.chars().all(|c| c.is_ascii_lowercase()) && t != "asr" && t != "stt")
        .collect();
    HubModel { repo: entry.id, downloads: entry.downloads, license, languages }
}

/// The versions of a model, smallest first.
pub async fn hub_files(repo: &str) -> Result<Vec<HubFile>> {
    check_repo(repo)?;
    let url = format!("https://huggingface.co/api/models/{repo}/tree/main");
    let tree: Vec<TreeEntry> = client()?.get(url).send().await?.error_for_status()?.json().await?;
    let mut files: Vec<HubFile> =
        tree.into_iter().filter(|f| is_model_file(&f.path)).map(|f| HubFile { file: f.path, size: f.size }).collect();
    files.sort_by_key(|f| f.size);
    Ok(files)
}

/// `owner/name`, with nothing that could lead to another address.
fn check_repo(repo: &str) -> Result<()> {
    let part = |s: &str| !s.is_empty() && s != "." && s != ".." && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    match repo.split_once('/') {
        Some((owner, name)) if part(owner) && part(name) => Ok(()),
        _ => bail!("not a Hugging Face model"),
    }
}

/// A plain GGUF file name: it becomes a file on this computer.
fn is_model_file(file: &str) -> bool {
    file.ends_with(".gguf") && !file.starts_with('.') && file.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

/// A model that is not in Waffle's own list, chosen from Hugging Face or found in the models folder.
/// The few strings live as long as the app, like those of the built-in list.
fn custom_spec(file: &str, size_label: String, url: String) -> PluginSpec {
    fn keep(s: String) -> &'static str {
        Box::leak(s.into_boxed_str())
    }
    let path = keep(format!("{SPEECH_DIR}/{file}"));
    PluginSpec {
        id: keep(format!("hub:{file}")),
        name: keep(file.trim_end_matches(".gguf").to_string()),
        category: PluginCategory::LocalSpeechModel,
        size_label: keep(size_label),
        description: "",
        install_rel_path: path,
        verify_rel_file: path,
        source: PluginSource::DirectFile { url: keep(url) },
    }
}

pub fn hub_spec(repo: &str, file: &str, size: u64) -> Result<PluginSpec> {
    check_repo(repo)?;
    if !is_model_file(file) {
        bail!("not a model file");
    }
    Ok(custom_spec(file, size_text(size), format!("https://huggingface.co/{repo}/resolve/main/{file}")))
}

/// Models downloaded from Hugging Face in an earlier session.
pub fn installed_custom_specs(catalog: &[PluginSpec]) -> Vec<PluginSpec> {
    let Ok(entries) = std::fs::read_dir(crate::plugins::plugins_root().join(SPEECH_DIR)) else { return Vec::new() };
    entries
        .flatten()
        .filter_map(|e| Some((e.file_name().into_string().ok()?, e.metadata().ok()?.len())))
        .filter(|(file, _)| is_model_file(file) && !catalog.iter().any(|s| s.install_rel_path.ends_with(&format!("/{file}"))))
        .map(|(file, size)| custom_spec(&file, size_text(size), String::new()))
        .collect()
}

fn size_text(bytes: u64) -> String {
    let mb = bytes as f64 / 1_000_000.0;
    if mb >= 1000.0 {
        format!("{:.1} GB", mb / 1000.0)
    } else {
        format!("{mb:.0} MB")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(langs: &[&str]) -> &'static str {
        recommended(&langs.iter().map(|l| l.to_string()).collect::<Vec<_>>()).id
    }

    #[test]
    fn recommends_the_first_model_that_knows_every_language() {
        assert_eq!(pick(&["es", "en"]), "cohere-nano");
        assert_eq!(pick(&["en", "ja"]), "cohere-nano");
        assert_eq!(pick(&["en", "ru"]), "parakeet-ultra");
        assert_eq!(pick(&["en", "hi"]), "qwen-asr-small");
        assert_eq!(pick(&["en", "ca"]), "whisper-turbo-gguf");
        assert_eq!(pick(&["ru", "ja"]), "qwen-asr-small"); // neither Cohere nor Parakeet knows both
        assert_eq!(pick(&["xx"]), "whisper-turbo-gguf");
    }

    #[test]
    fn suggests_the_accurate_model_only_for_languages_it_knows() {
        let accurate = |langs: &[&str]| {
            recommended_accurate(&langs.iter().map(|l| l.to_string()).collect::<Vec<_>>()).map(|m| m.id)
        };
        assert_eq!(accurate(&["es", "en"]), Some("cohere-2"));
        assert_eq!(accurate(&["en", "ru"]), None);
    }

    #[test]
    fn every_listed_model_can_be_downloaded() {
        let catalog = crate::plugins::plugin_catalog();
        for info in SPEECH_MODELS {
            let spec = catalog.iter().find(|p| p.id == info.id).unwrap_or_else(|| panic!("{} has no download", info.id));
            assert_eq!(engine_id(spec.install_rel_path), "transcribe-cpp-engine");
        }
    }

    #[test]
    fn hub_names_cannot_leave_the_models_folder() {
        assert!(hub_spec("handy-computer/parakeet-ultra-gguf", "parakeet-ultra-Q8_0.gguf", 1).is_ok());
        for (repo, file) in [("a/b", "../x.gguf"), ("a/b", "c\\x.gguf"), ("a/b", "x.exe"), ("../b", "x.gguf"), ("a/b/c", "x.gguf"), ("a", "x.gguf")] {
            assert!(hub_spec(repo, file, 1).is_err(), "{repo} {file}");
        }
    }

    #[test]
    fn reads_languages_and_license_from_hub_tags() {
        let tags = ["transcribe.cpp", "gguf", "asr", "en", "yue", "license:apache-2.0", "region:us"].map(String::from).to_vec();
        let m = hub_model(HubEntry { id: "a/b".into(), downloads: 3, tags });
        assert_eq!(m.languages, ["en", "yue"]);
        assert_eq!(m.license, "apache-2.0");
    }
}

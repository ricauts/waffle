//! Which models each AI provider offers, by name and version. No version is written in Waffle: the
//! app stores a line, such as "claude-sonnet-latest", and looks up which version that is today, so new
//! models are used as soon as the provider lists them.

use super::run_cli_with_stdin;
use crate::models::{AiProviderKind, AppConfig};
use crate::plugins::{is_plugin_installed, plugin_catalog, which_in_path, PluginCategory};
use anyhow::{anyhow, Context, Result};
use serde::Serialize;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ModelOption {
    /// What the provider is asked for. Empty lets a plan's own app choose.
    pub id: String,
    pub name: String,
    /// Price or size, if known.
    pub detail: String,
    /// For the newest of a line, the version that is today.
    #[serde(skip)]
    pub now: Option<String>,
}

impl ModelOption {
    fn new(id: &str, name: impl Into<String>) -> Self {
        Self { id: id.into(), name: name.into(), detail: String::new(), now: None }
    }
}

/// The Claude app's own names for its lines, to choose from without a connection.
const CLAUDE_LINES: [&str; 4] = ["sonnet", "opus", "haiku", "fable"];

/// OpenRouter's list is public, so it needs no key and is told nothing about the person.
const OPENROUTER_LIST: &str = "https://openrouter.ai/api/v1/models";

/// What there is to choose from until the provider answers.
pub fn presets(provider: AiProviderKind) -> Vec<ModelOption> {
    match provider {
        AiProviderKind::ClaudeSubscription => {
            CLAUDE_LINES.iter().map(|id| ModelOption::new(id, model_name(id))).collect()
        }
        AiProviderKind::LocalLlamaCpp => plugin_catalog()
            .into_iter()
            .filter(|p| p.category == PluginCategory::LocalLlmModel)
            .filter(|p| !p.name.ends_with("(older)") || is_plugin_installed(p))
            .map(|p| ModelOption {
                detail: p.size_label.into(),
                ..ModelOption::new(p.install_rel_path.trim_start_matches("models/"), p.name)
            })
            .collect(),
        AiProviderKind::CustomOpenAiLlm | AiProviderKind::OllamaLocal | AiProviderKind::LmStudioLocal => Vec::new(),
        _ => vec![ModelOption::new(provider.default_model(), model_name(provider.default_model()))],
    }
}

/// The line and version of a model: "anthropic/claude-opus-5-6-20261221" is ("claude-opus", [5, 6]).
fn line_and_version(id: &str) -> (String, Vec<u32>) {
    let (mut words, mut version, mut dated) = (Vec::new(), Vec::new(), false);
    for part in id.rsplit('/').next().unwrap_or(id).split('-') {
        // What follows a year or a date is part of the date.
        dated |= part.len() >= 4 && part.bytes().all(|b| b.is_ascii_digit());
        if !part.starts_with(|c: char| c.is_ascii_digit()) {
            words.push(part);
        } else if !dated {
            version.extend(part.split('.').map_while(|n| {
                n.trim_end_matches(|c: char| c.is_ascii_alphabetic()).parse::<u32>().ok()
            }));
        }
    }
    (words.join("-"), version)
}

/// The highest version of a line.
fn newest_of_line<'a>(line: &str, ids: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    ids.map(|id| (line_and_version(id), id))
        .filter(|((words, version), id)| words == line && !version.is_empty() && !id.contains(':'))
        .max_by(|((_, a), x), ((_, b), y)| a.cmp(b).then(y.len().cmp(&x.len())))
        .map(|(_, id)| id)
}

/// Puts the newest of the most recent lines before all the versions, which come newest first.
fn with_newest_lines(models: Vec<ModelOption>) -> Vec<ModelOption> {
    const LINES: usize = 6;
    let mut lines: Vec<String> = Vec::new();
    for (line, version) in models.iter().map(|m| line_and_version(&m.id)) {
        if !version.is_empty() && !lines.contains(&line) && lines.len() < LINES {
            lines.push(line);
        }
    }
    let newest = lines.iter().filter_map(|line| {
        let now = newest_of_line(line, models.iter().map(|m| m.id.as_str()))?;
        Some(ModelOption { now: Some(now.into()), ..ModelOption::new(&format!("{line}-latest"), format!("{} (newest)", model_name(now))) })
    });
    newest.collect::<Vec<_>>().into_iter().chain(models).collect()
}

/// The last list each provider gave. Kept for a while, so an answer rarely waits for it.
static KNOWN: Mutex<Vec<(AiProviderKind, Instant, Vec<ModelOption>)>> = Mutex::new(Vec::new());
const KNOWN_FOR: Duration = Duration::from_secs(6 * 3600);

/// The model to ask the provider for: the version a line has today, or the exact model the person chose.
pub async fn current_model(config: &AppConfig) -> Result<String> {
    let provider = config.ai_provider;
    let id = config.active_ai_model();
    let is_line = match provider {
        AiProviderKind::ClaudeSubscription => !id.contains(|c: char| c.is_ascii_digit()),
        AiProviderKind::OpenAiApi | AiProviderKind::AnthropicApi | AiProviderKind::GroqLlmApi | AiProviderKind::GeminiApi => {
            id.ends_with("-latest")
        }
        AiProviderKind::OllamaLocal | AiProviderKind::LmStudioLocal | AiProviderKind::CustomOpenAiLlm => id.is_empty(),
        _ => false, // OpenRouter does it itself, and the other plans choose by themselves
    };
    if !is_line {
        return Ok(id);
    }
    let known = KNOWN.lock().unwrap().iter().find(|k| k.0 == provider && k.1.elapsed() < KNOWN_FOR).map(|k| k.2.clone());
    let models = match known {
        Some(models) => models,
        None => match list_models(config).await {
            Ok(models) => models,
            // The Claude app has a version of its own for each line.
            Err(_) if provider == AiProviderKind::ClaudeSubscription => return Ok(id),
            Err(e) => return Err(e).context("could not get its models"),
        },
    };
    // A line that no longer exists gives way to the first one listed.
    let model = models.iter().find(|m| m.id == id).or(models.first());
    Ok(model.map_or(id, |m| m.now.clone().unwrap_or_else(|| m.id.clone())))
}

/// A readable name for a model id: "anthropic/claude-opus-5-6-20261221" is "Claude Opus 5.6".
/// Ids of local servers and other files are shown as they are.
pub fn model_name(id: &str) -> String {
    if id.is_empty() {
        return "Default model".into();
    }
    if CLAUDE_LINES.contains(&id) {
        return format!("{} (newest)", model_name(&format!("claude-{id}")));
    }
    if id.ends_with(".gguf") {
        let ours = plugin_catalog().into_iter().find(|p| p.install_rel_path.ends_with(id));
        return ours.and_then(|p| p.name.split(" (").next()).unwrap_or(id).into();
    }
    if id.contains(':') {
        return id.into();
    }
    let mut name = String::new();
    let mut after_number = false;
    for part in id.rsplit('/').next().unwrap_or(id).split('-') {
        let number = part.starts_with(|c: char| c.is_ascii_digit());
        if part.len() == 8 && part.bytes().all(|b| b.is_ascii_digit()) {
            continue; // release date
        }
        if part == "latest" {
            name.push_str(" (newest)");
            continue;
        }
        if !name.is_empty() {
            // Claude writes 5.6 as 5-6.
            let whole = part.bytes().all(|b| b.is_ascii_digit());
            name.push(if after_number && whole { '.' } else { ' ' });
        }
        match part {
            "gpt" | "oss" => name.push_str(&part.to_uppercase()),
            _ => {
                let mut letters = part.chars();
                name.extend(letters.next().map(|c| c.to_ascii_uppercase()));
                name.push_str(letters.as_str());
            }
        }
        after_number = number;
    }
    name
}

/// Asks the chosen provider for its models, newest first where it says how new they are.
pub async fn list_models(config: &AppConfig) -> Result<Vec<ModelOption>> {
    let models = fetch_models(config).await?;
    let mut known = KNOWN.lock().unwrap();
    known.retain(|k| k.0 != config.ai_provider);
    known.push((config.ai_provider, Instant::now(), models.clone()));
    Ok(models)
}

async fn fetch_models(config: &AppConfig) -> Result<Vec<ModelOption>> {
    let provider = config.ai_provider;
    let key = config.active_ai_api_key();
    let get = |url: String| async move {
        let client = reqwest::Client::builder().timeout(Duration::from_secs(15)).build()?;
        let request = client.get(url);
        let request = match provider {
            AiProviderKind::AnthropicApi => {
                request.header("x-api-key", key).header("anthropic-version", "2023-06-01")
            }
            AiProviderKind::GeminiApi => request.header("x-goog-api-key", key),
            _ if key.is_empty() => request,
            _ => request.bearer_auth(key),
        };
        anyhow::Ok(request.send().await?.error_for_status()?.json::<Value>().await?)
    };
    let models = match provider {
        // The Claude app only knows the versions it was built with, but takes newer ones.
        AiProviderKind::ClaudeSubscription => claude_lines(&get(OPENROUTER_LIST.into()).await?),
        AiProviderKind::CodexSubscription => codex_models()?,
        AiProviderKind::AntigravitySubscription => tokio::task::spawn_blocking(antigravity_models).await??,
        // Its app has no way to list them.
        AiProviderKind::GeminiCliSubscription | AiProviderKind::LocalLlamaCpp => presets(provider),
        AiProviderKind::OpenRouterApi => openrouter_models(&get(OPENROUTER_LIST.into()).await?),
        AiProviderKind::OpenAiApi => with_newest_lines(chat_models(&get("https://api.openai.com/v1/models".into()).await?)),
        AiProviderKind::GroqLlmApi => with_newest_lines(chat_models(&get("https://api.groq.com/openai/v1/models".into()).await?)),
        AiProviderKind::AnthropicApi => {
            with_newest_lines(chat_models(&get("https://api.anthropic.com/v1/models?limit=100".into()).await?))
        }
        AiProviderKind::GeminiApi => {
            with_newest_lines(gemini_models(&get("https://generativelanguage.googleapis.com/v1beta/models?pageSize=200".into()).await?))
        }
        AiProviderKind::CustomOpenAiLlm => {
            let base = config.custom_llm_url.trim().trim_end_matches("/chat/completions");
            chat_models(&get(format!("{base}/models")).await?)
        }
        AiProviderKind::LmStudioLocal => {
            chat_models(&get(format!("{}/v1/models", config.lm_studio_url.trim_end_matches('/'))).await?)
        }
        AiProviderKind::OllamaLocal => {
            let answer = get(format!("{}/api/tags", config.ollama_url.trim_end_matches('/'))).await?;
            list(&answer["models"])
                .filter_map(|m| {
                    let id = m["name"].as_str()?;
                    let detail = m["details"]["parameter_size"].as_str().unwrap_or("").into();
                    Some(ModelOption { detail, ..ModelOption::new(id, id) })
                })
                .collect()
        }
    };
    if models.is_empty() {
        return Err(anyhow!("it has no models"));
    }
    Ok(models)
}

fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

/// The newest version of each Claude line, out of OpenRouter's list: "~anthropic/claude-sonnet-latest"
/// says that there is a Sonnet, and "anthropic/claude-sonnet-5.6" is "claude-sonnet-5-6" in the Claude app.
fn claude_lines(answer: &Value) -> Vec<ModelOption> {
    let ids: Vec<&str> = list(&answer["data"]).filter_map(|m| m["id"].as_str()).collect();
    let mut lines: Vec<ModelOption> = ids
        .iter()
        .filter_map(|id| id.strip_prefix("~anthropic/claude-")?.strip_suffix("-latest"))
        .filter_map(|line| {
            let all = ids.iter().copied().filter(|id| id.starts_with("anthropic/"));
            let now = newest_of_line(&format!("claude-{line}"), all)?.trim_start_matches("anthropic/").replace('.', "-");
            Some(ModelOption { now: Some(now.clone()), ..ModelOption::new(line, format!("{} (newest)", model_name(&now))) })
        })
        .collect();
    lines.sort_by_key(|m| CLAUDE_LINES.iter().position(|line| m.id == *line).unwrap_or(usize::MAX));
    lines
}

fn codex_home() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".codex")))
}

/// Codex keeps the list it last downloaded, and the model picked in it, in its own folder.
fn codex_models() -> Result<Vec<ModelOption>> {
    let home = codex_home().ok_or_else(|| anyhow!("no user folder"))?;
    let settings = std::fs::read_to_string(home.join("config.toml")).unwrap_or_default();
    let chosen = settings
        .lines()
        .take_while(|line| !line.starts_with('['))
        .find_map(|line| line.strip_prefix("model")?.trim_start().strip_prefix('=')?.trim().trim_matches('"').into());
    let default = chosen.map_or_else(|| model_name(""), |id: &str| format!("{} (chosen in Codex)", model_name(id)));
    let mut models = vec![ModelOption::new("", default)];
    let cache = std::fs::read_to_string(home.join("models_cache.json")).unwrap_or_default();
    let cache: Value = serde_json::from_str(&cache).unwrap_or_default();
    models.extend(
        list(&cache["models"])
            .filter(|m| m["visibility"] == "list")
            .filter_map(|m| m["slug"].as_str())
            .map(|id| ModelOption::new(id, model_name(id))),
    );
    Ok(models)
}

fn antigravity_models() -> Result<Vec<ModelOption>> {
    let exe = which_in_path("agy").ok_or_else(|| anyhow!("Antigravity is not installed"))?;
    let lines = run_cli_with_stdin(&exe, &["models".to_string()], "")?;
    let mut models = presets(AiProviderKind::AntigravitySubscription);
    models.extend(lines.lines().filter_map(|line| line.split_once('\t')).map(|(id, _)| {
        // Its own names leave the version out: "Gemini Neon (High)".
        ModelOption::new(id.trim(), model_name(id.trim()))
    }));
    Ok(models)
}

/// Models that write text, out of a list in OpenAI's format, which Anthropic, Groq and LM Studio share.
fn chat_models(answer: &Value) -> Vec<ModelOption> {
    const OTHER_USES: &[&str] = &[
        "whisper", "transcribe", "tts", "audio", "realtime", "live", "image", "dall-e", "sora", "embed",
        "moderation", "guard", "orpheus", "search", "instruct-0914", "davinci", "babbage",
    ];
    let mut found: Vec<&Value> = list(&answer["data"])
        .filter(|m| m["id"].as_str().is_some_and(|id| !OTHER_USES.iter().any(|use_| id.contains(use_))))
        .collect();
    let age = |m: &Value| (m["created"].as_u64(), m["created_at"].as_str().map(str::to_string));
    found.sort_by_key(|m| std::cmp::Reverse(age(m)));
    found
        .into_iter()
        .filter_map(|m| {
            let id = m["id"].as_str()?;
            Some(ModelOption::new(id, m["display_name"].as_str().map_or_else(|| model_name(id), str::to_string)))
        })
        .collect()
}

fn gemini_models(answer: &Value) -> Vec<ModelOption> {
    const OTHER_USES: &[&str] = &["tts", "image", "banana", "live", "robotics", "computer", "embed"];
    let mut models: Vec<ModelOption> = list(&answer["models"])
        .filter(|m| list(&m["supportedGenerationMethods"]).any(|method| method == "generateContent"))
        .filter_map(|m| Some((m["name"].as_str()?.trim_start_matches("models/"), m["displayName"].as_str())))
        .filter(|(id, _)| id.starts_with("gemini") && !OTHER_USES.iter().any(|use_| id.contains(use_)))
        .map(|(id, name)| ModelOption::new(id, name.unwrap_or(id)))
        .collect();
    // It does not say how new they are.
    models.sort_by_key(|m| std::cmp::Reverse(line_and_version(&m.id).1));
    models
}

fn openrouter_models(answer: &Value) -> Vec<ModelOption> {
    let mut found: Vec<(&str, Option<&str>, &Value)> = Vec::new();
    let text = |m: &&Value| list(&m["architecture"]["output_modalities"]).any(|out| out == "text");
    let ids: Vec<&str> = list(&answer["data"]).filter(text).filter_map(|m| m["id"].as_str()).collect();
    for m in list(&answer["data"]).filter(text) {
        let Some(id) = m["id"].as_str().filter(|id| !id.ends_with(":batch")) else { continue };
        // "~openai/gpt-sol-latest" always leads to the newest version of that line.
        let now = id.strip_prefix('~').and_then(|alias| {
            let (maker, line) = alias.strip_suffix("-latest")?.split_once('/')?;
            newest_of_line(line, ids.iter().copied().filter(|id| id.split('/').next() == Some(maker)))
        });
        found.push((id, now, m));
    }
    let created = |id: &str| found.iter().find(|f| f.0 == id).and_then(|f| f.2["created"].as_u64());
    let mut order: Vec<usize> = (0..found.len()).collect();
    // The lines first, the ones renewed last on top; then every version, newest first.
    order.sort_by_key(|i| {
        let (id, now, _) = found[*i];
        (now.is_none(), std::cmp::Reverse(created(now.unwrap_or(id))))
    });
    order
        .into_iter()
        .map(|i| {
            let (id, now, m) = found[i];
            let price = m["pricing"]["prompt"].as_str().and_then(|p| p.parse::<f64>().ok()).filter(|p| *p >= 0.0);
            let name = now.map_or_else(|| m["name"].as_str().unwrap_or(id).into(), |now| format!("{} (newest)", model_name(now)));
            ModelOption { detail: price.map_or(String::new(), |p| format!("${:.2}/1M", p * 1_000_000.0)), ..ModelOption::new(id, name) }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_become_names_with_their_version() {
        for (id, name) in [
            ("claude-opus-5-6", "Claude Opus 5.6"),
            ("anthropic/claude-haiku-4-5-20251001", "Claude Haiku 4.5"),
            ("gpt-6.2-sol", "GPT 6.2 Sol"),
            ("openai/gpt-oss-120b", "GPT OSS 120b"),
            ("gemini-4-neon-high", "Gemini 4 Neon High"),
            ("~google/gemini-neon-latest", "Gemini Neon (newest)"),
            ("sonnet", "Claude Sonnet (newest)"),
            ("qwen3.5:4b", "qwen3.5:4b"),
            ("gemma-4-E2B-it-Q4_0.gguf", "Gemma 4 E2B"),
        ] {
            assert_eq!(model_name(id), name);
        }
    }

    #[test]
    fn the_newest_version_of_a_line_is_found_without_knowing_it() {
        for (id, line, version) in [
            ("anthropic/claude-opus-5-6-20261221", "claude-opus", vec![5, 6]),
            ("gpt-6-luna", "gpt-luna", vec![6]),
            ("gpt-5-2025-08-07", "gpt", vec![5]),
            ("openai/gpt-oss-120b", "gpt-oss", vec![120]),
            ("claude-sonnet-latest", "claude-sonnet-latest", vec![]),
        ] {
            assert_eq!(line_and_version(id), (line.to_string(), version), "{id}");
        }
        let ids = ["claude-sonnet-5", "claude-sonnet-5-6-20261221", "claude-sonnet-5-6", "claude-sonnet-5-5", "claude-opus-7"];
        assert_eq!(newest_of_line("claude-sonnet", ids.into_iter()), Some("claude-sonnet-5-6"));
    }

    #[test]
    fn claude_lines_come_with_todays_version() {
        let answer = serde_json::json!({ "data": [
            { "id": "anthropic/claude-sonnet-5.5" }, { "id": "anthropic/claude-sonnet-9.1" }, { "id": "anthropic/claude-sonnet-9.1:batch" },
            { "id": "~anthropic/claude-sonnet-latest" }, { "id": "~anthropic/claude-new-latest" }, { "id": "anthropic/claude-new-1" },
        ]});
        let lines: Vec<_> = claude_lines(&answer).into_iter().map(|m| (m.id, m.name, m.now.unwrap())).collect();
        let line = |id: &str, name: &str, now: &str| (id.to_string(), name.to_string(), now.to_string());
        assert_eq!(lines, [
            line("sonnet", "Claude Sonnet 9.1 (newest)", "claude-sonnet-9-1"),
            line("new", "Claude New 1 (newest)", "claude-new-1"),
        ]);
    }

    #[test]
    fn openrouter_aliases_say_which_version_they_are_now() {
        let model = |id: &str, created: u64| {
            serde_json::json!({ "id": id, "name": id, "created": created, "pricing": { "prompt": "0.000002" },
                "architecture": { "output_modalities": ["text"] } })
        };
        let answer = serde_json::json!({ "data": [
            model("openai/gpt-6.2-sol-pro", 9), model("openai/gpt-6.2-sol", 8), model("openai/gpt-6-sol", 5),
            model("~openai/gpt-sol-latest", 1),
        ]});
        let first = &openrouter_models(&answer)[0];
        assert_eq!((first.id.as_str(), first.name.as_str()), ("~openai/gpt-sol-latest", "GPT 6.2 Sol (newest)"));
        assert_eq!(first.detail, "$2.00/1M");
    }

    #[test]
    fn newest_text_models_come_first() {
        let answer = serde_json::json!({ "data": [
            { "id": "gpt-6-luna", "created": 5 }, { "id": "whisper-1", "created": 9 }, { "id": "gpt-6.3-astra", "created": 8 },
        ]});
        let ids: Vec<String> = chat_models(&answer).into_iter().map(|m| m.id).collect();
        assert_eq!(ids, ["gpt-6.3-astra", "gpt-6-luna"]);
        let first = &with_newest_lines(chat_models(&answer))[0];
        assert_eq!((first.id.as_str(), first.name.as_str(), first.now.as_deref()), ("gpt-astra-latest", "GPT 6.3 Astra (newest)", Some("gpt-6.3-astra")));
    }
}

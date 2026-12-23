use crate::models::AppConfig;
use anyhow::Result;
use std::fs;
use std::path::PathBuf;

pub fn config_path() -> PathBuf {
    crate::paths::config_file()
}

/// The models versions up to 0.6 chose on their own, some of them already retired. Now a line is kept
/// instead, whose newest version is looked up.
const OLD_DEFAULT_AI_MODELS: [&str; 5] =
    ["anthropic/claude-sonnet-4.6", "claude-sonnet-4-6", "gpt-4o-mini", "llama-3.3-70b-versatile", "gemini-2.5-flash"];

pub fn load_config() -> AppConfig {
    let path = config_path();
    if let Ok(content) = fs::read_to_string(&path) {
        if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&content) {
            if OLD_DEFAULT_AI_MODELS.contains(&cfg.ai_model.as_str()) {
                cfg.ai_model = cfg.ai_provider.default_model().into();
            }
            return cfg;
        }
    }
    AppConfig::default()
}

pub fn save_config(config: &AppConfig) -> Result<()> {
    let json = serde_json::to_string_pretty(config)?;
    fs::write(config_path(), json)?;
    Ok(())
}

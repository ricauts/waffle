use crate::models::AppConfig;
use anyhow::Result;
use std::fs;
use std::path::PathBuf;

pub fn config_path() -> PathBuf {
    PathBuf::from("config.json")
}

pub fn load_config() -> AppConfig {
    let path = config_path();
    if let Ok(content) = fs::read_to_string(&path) {
        if let Ok(cfg) = serde_json::from_str::<AppConfig>(&content) {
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

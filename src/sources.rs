use serde::Deserialize;

use crate::config::Config;

#[derive(Clone, Debug, Deserialize)]
pub struct SourceSpec {
    pub id: String,
    pub name: String,
    pub category: String,
    #[serde(default)]
    pub inputs: Vec<String>,
    #[serde(default = "default_access")]
    pub access: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_collector")]
    pub collector: String,
    #[serde(default)]
    pub priority: u32,
}

fn default_access() -> String {
    "free".to_string()
}
fn default_true() -> bool {
    true
}
fn default_collector() -> String {
    "search".to_string()
}

#[derive(Debug, Deserialize)]
struct Registry {
    sources: Vec<SourceSpec>,
}

pub fn load(path: &str) -> anyhow::Result<Vec<SourceSpec>> {
    let raw = std::fs::read_to_string(path)?;
    let registry: Registry = serde_yaml::from_str(&raw)?;
    Ok(registry.sources)
}

pub fn skip_reason(source: &SourceSpec, cfg: &Config) -> Option<String> {
    if !source.enabled {
        return Some("источник выключён".to_string());
    }
    match source.access.as_str() {
        "paid" => Some("нужен платный ключ".to_string()),
        "login" => Some("нужен вход в аккаунт (не используется)".to_string()),
        "tor" if !cfg.tor_enabled => Some("Tor выключен".to_string()),
        "manual" => Some("только ручная проверка".to_string()),
        _ => None,
    }
}

pub fn matches(source: &SourceSpec, kinds: &[String]) -> bool {
    let mut expanded = kinds.to_vec();
    if kinds.iter().any(|kind| kind == "tg") {
        expanded.push("username".to_string());
    }
    source.inputs.iter().any(|input| expanded.contains(input))
}

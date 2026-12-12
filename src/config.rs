use std::env;

use anyhow::{bail, ensure};

#[derive(Clone, Debug)]
pub struct Config {
    pub bot_token: String,
    pub allowed_chat_ids: Vec<i64>,
    pub max_concurrent: usize,
    pub request_timeout: u64,
    pub max_retries: u32,
    pub face_match_enabled: bool,
    pub face_match_threshold: u32,
    pub max_registry_dorks: usize,
    pub search_fallback: bool,
    pub scan_timeout_secs: u64,
    pub search_level: u8,
    pub tor_enabled: bool,
    pub tor_proxy: Option<String>,
    pub user_agent: String,
    pub sources_path: String,
    pub errors: Vec<String>,
}

fn parse_or<T: std::str::FromStr>(key: &str, default: T, errors: &mut Vec<String>) -> T {
    match env::var(key) {
        Ok(raw) => raw.parse::<T>().unwrap_or_else(|_| {
            errors.push(format!("{}: неверное число '{}'", key, raw));
            default
        }),
        Err(_) => default,
    }
}

pub fn redact(text: &str, secret: &str) -> String {
    if secret.is_empty() {
        return text.to_string();
    }
    text.replace(secret, "[REDACTED]")
}

impl Config {
    pub fn from_env() -> Self {
        let mut errors = Vec::new();
        let bot_token = env::var("BOT_TOKEN").unwrap_or_default();
        let allowed_chat_ids = env::var("ALLOWED_CHAT_IDS")
            .unwrap_or_default()
            .split(',')
            .filter_map(|x| {
                let value = x.trim();
                if value.is_empty() {
                    return None;
                }
                match value.parse::<i64>() {
                    Ok(id) => Some(id),
                    Err(_) => {
                        errors.push(format!("ALLOWED_CHAT_IDS: неверный id '{}'", value));
                        None
                    }
                }
            })
            .collect();
        let max_concurrent = parse_or("MAX_CONCURRENT", 32, &mut errors);
        let request_timeout = parse_or("REQUEST_TIMEOUT", 8, &mut errors);
        let max_retries = parse_or("MAX_RETRIES", 1, &mut errors);
        let search_fallback = env::var("SEARCH_FALLBACK")
            .map(|x| x.eq_ignore_ascii_case("true"))
            .unwrap_or(true);
        let scan_timeout_secs = parse_or("SCAN_TIMEOUT_SECS", 90, &mut errors);
        let face_match_threshold = parse_or("FACE_MATCH_THRESHOLD", 8, &mut errors);
        let max_registry_dorks = parse_or("MAX_REGISTRY_DORKS", 100, &mut errors);
        let search_level = parse_or("SEARCH_LEVEL", 2, &mut errors);
        let face_match_enabled = env::var("FACE_MATCH_ENABLED")
            .map(|x| x.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        let tor_enabled = env::var("TOR_ENABLED")
            .map(|x| x.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        let tor_proxy = env::var("TOR_PROXY").ok().filter(|x| !x.is_empty());
        let sources_path =
            env::var("SOURCES_PATH").unwrap_or_else(|_| "src/sources.yaml".to_string());
        Self {
            bot_token,
            allowed_chat_ids,
            max_concurrent,
            request_timeout,
            max_retries,
            face_match_enabled,
            face_match_threshold,
            max_registry_dorks,
            search_fallback,
            scan_timeout_secs,
            search_level,
            tor_enabled,
            tor_proxy,
            user_agent: "GodEye/0.1 (OSINT research)".to_string(),
            sources_path,
            errors,
        }
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        if let Some(error) = self.errors.first() {
            bail!("{}", error);
        }
        ensure!(
            (1..=128).contains(&self.max_concurrent),
            "MAX_CONCURRENT должен быть 1..=128"
        );
        ensure!(
            (1..=60).contains(&self.request_timeout),
            "REQUEST_TIMEOUT должен быть 1..=60"
        );
        ensure!(
            (10..=600).contains(&self.scan_timeout_secs),
            "SCAN_TIMEOUT_SECS должен быть 10..=600"
        );
        ensure!(self.max_retries <= 10, "MAX_RETRIES слишком велик");
        ensure!(
            (0..=64).contains(&self.face_match_threshold),
            "FACE_MATCH_THRESHOLD должен быть 0..=64"
        );
        ensure!(
            (1..=1000).contains(&self.max_registry_dorks),
            "MAX_REGISTRY_DORKS должен быть 1..=1000"
        );
        ensure!(
            (1..=3).contains(&self.search_level),
            "SEARCH_LEVEL должен быть 1, 2 или 3"
        );
        ensure!(
            std::path::Path::new(&self.sources_path).exists(),
            "файл источников не найден: {}",
            self.sources_path
        );
        if self.tor_enabled && self.tor_proxy.is_none() {
            bail!("TOR_ENABLED=true, но TOR_PROXY не задан");
        }
        Ok(())
    }

    pub fn is_allowed(&self, chat_id: i64) -> bool {
        self.allowed_chat_ids.is_empty() || self.allowed_chat_ids.contains(&chat_id)
    }
}

use std::{net::Ipv4Addr, sync::OnceLock};

use md5::Md5;
use regex::Regex;
use sha2::{Digest, Sha256};

use crate::models::Seed;

fn email_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[\w.+-]+@[\w-]+\.[\w.-]+").unwrap())
}

fn username_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?:^|\s)@([A-Za-z0-9_]{4,32})\b").unwrap())
}

fn tg_url_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"t\.me/([A-Za-z0-9_]{4,32})").unwrap())
}

fn phone_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?:\+?7|8)?[\s\-()]*\d[\d\s\-()]{9,14}").unwrap())
}

fn domain_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(?:[a-z0-9-]+\.)+[a-z]{2,}\b").unwrap())
}

fn ip_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(?:\d{1,3}\.){3}\d{1,3}\b").unwrap())
}

pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    format!("{:x}", hasher.finalize())
}

pub fn md5_hex(data: &[u8]) -> String {
    let mut hasher = Md5::new();
    hasher.update(data);
    format!("{:x}", hasher.finalize())
}

pub fn normalize_phone(raw: &str) -> String {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    let digits = if digits.len() == 11 && digits.starts_with('8') {
        format!("7{}", &digits[1..])
    } else {
        digits
    };
    if (7..=15).contains(&digits.len()) {
        format!("+{}", digits)
    } else {
        digits
    }
}

pub fn normalize_username(raw: &str) -> String {
    raw.trim()
        .trim_start_matches('@')
        .trim_start_matches("https://t.me/")
        .trim_start_matches("http://t.me/")
        .trim_start_matches("t.me/")
        .trim_end_matches('/')
        .to_lowercase()
}

pub fn parse_seeds(text: &str, photo: Option<&[u8]>) -> Vec<Seed> {
    let mut seeds: Vec<Seed> = Vec::new();
    let mut seen: Vec<(String, String)> = Vec::new();
    let mut add = |kind: &str, value: String| {
        let key = (kind.to_string(), value.clone());
        if !seen.contains(&key) {
            seen.push(key);
            seeds.push(Seed {
                kind: kind.to_string(),
                value: value.clone(),
                normalized: value,
            });
        }
    };

    let mut leftover = text.to_string();
    for mat in email_re().find_iter(text) {
        let raw = mat.as_str();
        let value = raw.to_lowercase();
        add("email", value);
        leftover = leftover.replace(raw, " ");
    }
    for cap in username_re().captures_iter(text) {
        let value = normalize_username(&cap[1]);
        add("tg", value);
        leftover = leftover.replace(cap[0].trim(), " ");
    }
    for cap in tg_url_re().captures_iter(text) {
        let value = normalize_username(&cap[1]);
        add("tg", value);
        leftover = leftover.replace(&cap[0], " ");
    }
    for mat in phone_re().find_iter(text) {
        let value = normalize_phone(mat.as_str());
        if value.len() >= 8 {
            add("phone", value);
        }
        leftover = leftover.replace(mat.as_str(), " ");
    }
    for mat in ip_re().find_iter(text) {
        if mat.as_str().parse::<Ipv4Addr>().is_ok() {
            add("ip", mat.as_str().to_string());
            leftover = leftover.replace(mat.as_str(), " ");
        }
    }
    let leftover_lower = leftover.to_lowercase();
    for mat in domain_re().find_iter(&leftover_lower) {
        add("domain", mat.as_str().to_string());
        leftover = leftover.replace(mat.as_str(), " ");
    }
    let name: String = leftover.split_whitespace().collect::<Vec<_>>().join(" ");
    if !name.is_empty() {
        add("name", name);
    }
    if let Some(bytes) = photo {
        add("photo", sha256_hex(bytes));
    }
    seeds
}

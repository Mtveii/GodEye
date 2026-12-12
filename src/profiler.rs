use std::collections::{HashMap, HashSet};

use regex::Regex;
use scraper::{Html, Selector};

use crate::{
    collectors::base,
    models::{Finding, Profile, ProfileAttribute},
};

const CITIES: &[&str] = &[
    "Москва",
    "Санкт-Петербург",
    "Новосибирск",
    "Екатеринбург",
    "Казань",
    "Нижний Новгород",
    "Челябинск",
    "Самара",
    "Омск",
    "Ростов-на-Дону",
    "Уфа",
    "Пермь",
    "Краснодар",
    "Воронеж",
    "Сочи",
    "Калининград",
    "Владивосток",
    "Тюмень",
    "Тольятти",
    "Ижевск",
    "Барнаул",
    "Ульяновск",
    "Иркутск",
    "Хабаровск",
    "Ярославль",
    "Киев",
    "Минск",
    "Алматы",
    "Ташкент",
    "Лондон",
    "Берлин",
    "Нью-Йорк",
    "Париж",
    "Тбилиси",
    "Ереван",
];

const NAME_STOPWORDS: &[&str] = &[
    "telegram",
    "instagram",
    "youtube",
    "facebook",
    "linkedin",
    "github",
    "profile",
    "профиль",
    "канал",
    "channel",
    "vkontakte",
    "вконтакте",
    "подписчик",
    "subscribers",
    "последние",
    "latest",
    "посты",
    "posts",
];

#[derive(Clone)]
struct Candidate {
    value: String,
    weight: f64,
    sources: HashSet<String>,
}

fn page_parts(html: &str) -> (String, String) {
    let document = Html::parse_document(html);
    let title = Selector::parse("title")
        .ok()
        .and_then(|selector| document.select(&selector).next())
        .map(|node| node.text().collect::<String>())
        .unwrap_or_default();
    let mut parts: Vec<String> = Vec::new();
    if let Ok(selector) = Selector::parse("meta") {
        for node in document.select(&selector) {
            if let Some(content) = node.value().attr("content") {
                parts.push(content.to_string());
            }
        }
    }
    if let Ok(selector) = Selector::parse("body") {
        if let Some(node) = document.select(&selector).next() {
            parts.push(node.text().collect::<Vec<_>>().join(" "));
        }
    }
    (title, parts.join(" ").chars().take(20000).collect())
}

fn phone_value(raw: &str) -> Option<String> {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() != 11 || !(digits.starts_with('7') || digits.starts_with('8')) {
        return None;
    }
    let normalized = match digits.strip_prefix('8') {
        Some(rest) => format!("7{}", rest),
        None => digits,
    };
    Some(format!("+{}", normalized))
}

fn extract_phones(text: &str) -> Vec<String> {
    let pattern = r"(?:\+?7|8)[\d\s()\-]{9,14}";
    let re = Regex::new(pattern).unwrap();
    let mut out = Vec::new();
    for capture in re.find_iter(text) {
        let raw = capture.as_str();
        let start = capture.start().min(text.len());
        let end = (capture.end() + 60).min(text.len());
        let context = text[start..end].to_lowercase();
        let looks_like_phone = raw.starts_with('+')
            || context.contains("тел")
            || context.contains("phone")
            || context.contains("mobile");
        if !looks_like_phone {
            continue;
        }
        if let Some(value) = phone_value(raw) {
            if !out.contains(&value) {
                out.push(value);
            }
        }
    }
    out.truncate(5);
    out
}

fn extract_emails(text: &str) -> Vec<String> {
    let re = Regex::new(r"[\w.+-]+@[\w-]+\.[\w.-]+").unwrap();
    let mut out = Vec::new();
    for capture in re.find_iter(text) {
        let value = capture.as_str().to_lowercase();
        if !out.contains(&value) {
            out.push(value);
        }
    }
    out.truncate(5);
    out
}

fn extract_birthdays(text: &str) -> Vec<String> {
    let re =
        Regex::new(r"\b(?:\d{1,2}\.){2}(?:19|20)\d{2}\b|\b(?:19|20)\d{2}-\d{2}-\d{2}\b").unwrap();
    let mut out = Vec::new();
    for capture in re.find_iter(text) {
        if !out.contains(&capture.as_str().to_string()) {
            out.push(capture.as_str().to_string());
        }
    }
    out.truncate(5);
    out
}

fn extract_names(title: &str, text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let re =
        Regex::new(r"(?:Имя|Name|ФИО|Full name)\s*[:—-]\s*([A-Za-zА-Яа-яЁё\- ]{3,60})").unwrap();
    for capture in re.captures_iter(text) {
        let value = capture[1]
            .split_whitespace()
            .take(4)
            .collect::<Vec<_>>()
            .join(" ");
        if value.len() >= 3 && !out.contains(&value) {
            out.push(value);
        }
    }
    let mut head = title;
    for separator in ["(", " / ", " | ", " – ", " — "] {
        head = head.split(separator).next().unwrap_or(head);
    }
    let words: Vec<&str> = head
        .split_whitespace()
        .filter(|word| {
            let lower = word.to_lowercase();
            word.chars()
                .next()
                .map(|c| c.is_uppercase())
                .unwrap_or(false)
                && word.chars().all(|c| c.is_alphanumeric() || c == '-')
                && word.len() > 1
                && !word.contains('=')
                && !NAME_STOPWORDS.iter().any(|stop| lower.contains(stop))
        })
        .collect();
    if (2..=4).contains(&words.len()) {
        let candidate = words.join(" ");
        if !out.contains(&candidate) {
            out.push(candidate);
        }
    }
    out.truncate(5);
    out
}

fn extract_cities(text: &str) -> Vec<String> {
    let tokens: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric() && c != '-')
        .collect();
    let mut out = Vec::new();
    for city in CITIES {
        if tokens.iter().any(|token| token.eq_ignore_ascii_case(city))
            && !out.contains(&city.to_string())
        {
            out.push(city.to_string());
        }
    }
    out
}

fn into_attributes(map: HashMap<String, Candidate>) -> Vec<ProfileAttribute> {
    let mut attributes: Vec<ProfileAttribute> = map
        .into_values()
        .map(|candidate| ProfileAttribute {
            value: candidate.value,
            confidence: (candidate.weight + 0.2 * candidate.sources.len().saturating_sub(1) as f64)
                .min(0.99),
            sources: candidate.sources.len(),
        })
        .collect();
    attributes.sort_by(|a, b| {
        b.confidence
            .partial_cmp(&a.confidence)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    attributes.truncate(3);
    attributes
}

pub fn build_profile(findings: &[Finding]) -> Profile {
    let mut names: HashMap<String, Candidate> = HashMap::new();
    let mut phones: HashMap<String, Candidate> = HashMap::new();
    let mut cities: HashMap<String, Candidate> = HashMap::new();
    let mut emails: HashMap<String, Candidate> = HashMap::new();
    let mut birthdays: HashMap<String, Candidate> = HashMap::new();
    let mut usernames: HashMap<String, Candidate> = HashMap::new();

    for finding in findings {
        let source = if finding.platform.is_empty() {
            finding.source_id.clone()
        } else {
            finding.platform.clone()
        };
        for (key, values) in &finding.identifiers {
            if key == "username" || key == "tg" {
                for value in values {
                    let entry = usernames.entry(value.clone()).or_insert_with(|| Candidate {
                        value: value.clone(),
                        weight: 0.0,
                        sources: HashSet::new(),
                    });
                    entry.weight = entry.weight.max(finding.confidence);
                    entry.sources.insert(source.clone());
                }
            }
        }
        let html = match base::cached_body(&finding.url) {
            Some(html) => html,
            None => continue,
        };
        let (title, text) = page_parts(&html);
        let add = |map: &mut HashMap<String, Candidate>, values: Vec<String>| {
            for value in values {
                let entry = map.entry(value.clone()).or_insert_with(|| Candidate {
                    value,
                    weight: 0.0,
                    sources: HashSet::new(),
                });
                entry.weight = entry.weight.max(finding.confidence);
                entry.sources.insert(source.clone());
            }
        };
        add(&mut phones, extract_phones(&text));
        add(&mut emails, extract_emails(&text));
        add(&mut birthdays, extract_birthdays(&text));
        add(&mut names, extract_names(&title, &text));
        add(&mut cities, extract_cities(&text));
    }

    Profile {
        names: into_attributes(names),
        phones: into_attributes(phones),
        cities: into_attributes(cities),
        emails: into_attributes(emails),
        birthdays: into_attributes(birthdays),
        usernames: into_attributes(usernames),
    }
}

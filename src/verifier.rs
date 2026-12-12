use std::{collections::HashMap, sync::Arc};

use reqwest::Client;
use scraper::{Html, Selector};
use tokio::{sync::Semaphore, task::JoinSet};

use crate::{collectors::base, config::Config, models::Finding};

const TITLE_SIGNALS: &[&str] = &[
    "404",
    "not found",
    "page not found",
    "user not found",
    "profile not found",
    "страница не найдена",
    "такой страницы нет",
    "пользователь не найден",
    "профиль не найден",
];

const BODY_SIGNALS: &[&str] = &[
    "404 not found",
    "page not found",
    "user not found",
    "profile not found",
    "no such user",
    "doesn't exist",
    "страница не найдена",
    "такой страницы нет",
    "пользователь не найден",
    "профиль не найден",
];

fn has_any(text: &str, signals: &[&str]) -> bool {
    let lower = text.to_lowercase();
    signals.iter().any(|signal| lower.contains(signal))
}

pub fn is_not_found_page(html: &str) -> bool {
    let document = Html::parse_document(html);
    let title = Selector::parse("title")
        .ok()
        .and_then(|selector| document.select(&selector).next())
        .map(|node| node.text().collect::<String>())
        .unwrap_or_default();
    if has_any(&title, TITLE_SIGNALS) {
        return true;
    }
    let body = Selector::parse("body")
        .ok()
        .and_then(|selector| document.select(&selector).next())
        .map(|node| node.text().collect::<Vec<_>>().join(" "))
        .unwrap_or_default();
    let short: String = body.chars().take(600).collect();
    short.len() < 1000 && has_any(&short, BODY_SIGNALS)
}

fn meta_content(document: &Html, key: &str, value: &str) -> String {
    Selector::parse("meta")
        .ok()
        .and_then(|selector| {
            document
                .select(&selector)
                .find(|node| node.value().attr(key) == Some(value))
        })
        .and_then(|node| node.value().attr("content").map(str::to_string))
        .unwrap_or_default()
}

fn parsed_info(html: &str) -> String {
    let document = Html::parse_document(html);
    let title = Selector::parse("title")
        .ok()
        .and_then(|selector| document.select(&selector).next())
        .map(|node| node.text().collect::<String>().trim().to_string())
        .unwrap_or_default();
    let mut description = meta_content(&document, "name", "description");
    if description.is_empty() {
        description = meta_content(&document, "property", "og:description");
    }
    let mut parts: Vec<String> = Vec::new();
    for part in [title, description] {
        if !part.is_empty() && !parts.contains(&part) {
            parts.push(part);
        }
    }
    parts.join(" — ")
}

async fn verify_url(client: &Client, cfg: &Config, url: &str) -> Option<(bool, String)> {
    let cached = base::fetch_raw(client, cfg, url, 2).await?;
    if !cached.ok {
        return Some((false, String::new()));
    }
    if cached.content_type.starts_with("image/") {
        return Some((true, String::new()));
    }
    let html = String::from_utf8_lossy(&cached.body);
    if is_not_found_page(&html) {
        return Some((false, String::new()));
    }
    Some((true, parsed_info(&html)))
}

pub async fn verify(
    client: &Client,
    cfg: &Config,
    findings: Vec<Finding>,
) -> (Vec<Finding>, usize) {
    let mut groups: HashMap<String, Vec<Finding>> = HashMap::new();
    let mut without_url = Vec::new();
    for finding in findings {
        if finding.url.is_empty() {
            without_url.push(finding);
        } else {
            groups.entry(finding.url.clone()).or_default().push(finding);
        }
    }
    let semaphore = Arc::new(Semaphore::new(cfg.max_concurrent.min(32)));
    let client = Arc::new(client.clone());
    let cfg = Arc::new(cfg.clone());
    let mut tasks = JoinSet::new();
    for url in groups.keys() {
        let url = url.clone();
        let client = client.clone();
        let cfg = cfg.clone();
        let semaphore = semaphore.clone();
        tasks.spawn(async move {
            let _permit = semaphore.acquire().await.unwrap();
            verify_url(&client, &cfg, &url)
                .await
                .map(|result| (url, result))
        });
    }
    let mut results: HashMap<String, (bool, String)> = HashMap::new();
    while let Some(result) = tasks.join_next().await {
        if let Ok(Some((url, outcome))) = result {
            results.insert(url, outcome);
        }
    }
    let mut out = without_url;
    let mut dropped = 0usize;
    for (url, mut findings) in groups {
        match results.get(&url) {
            Some((true, info)) => {
                if !info.is_empty() {
                    for finding in &mut findings {
                        let combined = if finding.snippet.is_empty()
                            || finding.snippet.ends_with(" profile")
                        {
                            info.clone()
                        } else if finding.snippet.contains(info) || info.contains(&finding.snippet)
                        {
                            if info.len() > finding.snippet.len() {
                                info.clone()
                            } else {
                                finding.snippet.clone()
                            }
                        } else {
                            format!("{} — {}", finding.snippet, info)
                        };
                        finding.snippet = combined.chars().take(300).collect();
                    }
                }
                out.extend(findings);
            }
            _ => dropped += findings.len(),
        }
    }
    (out, dropped)
}

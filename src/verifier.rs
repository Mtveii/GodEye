use std::sync::Arc;

use reqwest::{header::CONTENT_TYPE, Client};
use scraper::{Html, Selector};
use tokio::{sync::Semaphore, task::JoinSet};

use crate::{config::Config, models::Finding};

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

async fn verify_one(client: &Client, cfg: &Config, finding: Finding) -> Option<Finding> {
    let response = client
        .get(&finding.url)
        .header("User-Agent", &cfg.user_agent)
        .timeout(std::time::Duration::from_secs(8))
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let content_type = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_string();
    if content_type.starts_with("image/") {
        return Some(finding);
    }
    let html = response.text().await.ok()?;
    if is_not_found_page(&html) {
        return None;
    }
    Some(finding)
}

pub async fn verify(
    client: &Client,
    cfg: &Config,
    findings: Vec<Finding>,
) -> (Vec<Finding>, usize) {
    let semaphore = Arc::new(Semaphore::new(cfg.max_concurrent.min(12)));
    let client = Arc::new(client.clone());
    let cfg = Arc::new(cfg.clone());
    let mut tasks = JoinSet::new();
    let mut kept = Vec::new();
    for finding in findings {
        if finding.url.is_empty() {
            kept.push(finding);
            continue;
        }
        let client = client.clone();
        let cfg = cfg.clone();
        let semaphore = semaphore.clone();
        tasks.spawn(async move {
            let _permit = semaphore.acquire().await.unwrap();
            verify_one(&client, &cfg, finding).await
        });
    }
    let mut dropped = 0usize;
    while let Some(result) = tasks.join_next().await {
        match result {
            Ok(Some(finding)) => kept.push(finding),
            Ok(None) => dropped += 1,
            Err(_) => dropped += 1,
        }
    }
    (kept, dropped)
}

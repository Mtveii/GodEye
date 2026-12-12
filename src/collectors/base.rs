use std::{sync::Arc, time::Duration};

use reqwest::Client;
use scraper::{Html, Selector};
use tokio::{sync::Semaphore, task::JoinSet, time::sleep};

use crate::{
    config::Config,
    models::{Finding, Seed},
    sources::SourceSpec,
};

pub async fn fetch(client: &Client, cfg: &Config, url: &str) -> Option<String> {
    for attempt in 0..=cfg.max_retries {
        match client
            .get(url)
            .header("User-Agent", &cfg.user_agent)
            .timeout(Duration::from_secs(cfg.request_timeout))
            .send()
            .await
        {
            Ok(response) if response.status().is_success() => {
                return response.text().await.ok();
            }
            Ok(response) => {
                tracing::debug!("fetch {} -> HTTP {}", url, response.status());
                if attempt == cfg.max_retries {
                    return None;
                }
            }
            Err(error) if attempt == cfg.max_retries => {
                tracing::debug!("fetch {} failed: {}", url, error);
                return None;
            }
            Err(error) => {
                tracing::debug!("fetch {} retry: {}", url, error);
            }
        }
        sleep(Duration::from_millis(200 * (attempt as u64 + 1))).await;
    }
    None
}

pub async fn fetch_once(client: &Client, cfg: &Config, url: &str, seconds: u64) -> Option<String> {
    let response = client
        .get(url)
        .header("User-Agent", &cfg.user_agent)
        .timeout(Duration::from_secs(seconds))
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    response.text().await.ok()
}

pub async fn fetch_bytes(client: &Client, cfg: &Config, url: &str) -> Option<Vec<u8>> {
    let response = client
        .get(url)
        .header("User-Agent", &cfg.user_agent)
        .timeout(Duration::from_secs(cfg.request_timeout))
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    response.bytes().await.ok().map(|bytes| bytes.to_vec())
}

pub async fn exists(client: &Client, cfg: &Config, url: &str) -> bool {
    match client
        .get(url)
        .header("User-Agent", &cfg.user_agent)
        .timeout(Duration::from_secs(cfg.request_timeout.min(4)))
        .send()
        .await
    {
        Ok(response) => response.status().is_success(),
        Err(_) => false,
    }
}

pub async fn search_links(client: &Client, cfg: &Config, query: &str) -> Vec<(String, String)> {
    let mut all = Vec::new();
    let ddg = format!(
        "https://html.duckduckgo.com/html/?q={}",
        urlencoding::encode(query)
    );
    if let Some(html) = fetch_once(client, cfg, &ddg, 3).await {
        let doc = Html::parse_document(&html);
        if let Ok(selector) = Selector::parse("a.result__a") {
            for element in doc.select(&selector) {
                let title = element.text().collect::<String>().trim().to_string();
                let href = element.value().attr("href").unwrap_or_default();
                let url = href
                    .split("uddg=")
                    .nth(1)
                    .and_then(|x| x.split('&').next())
                    .map(urlencoding::decode)
                    .and_then(|x| x.ok().map(|s| s.into_owned()))
                    .unwrap_or_else(|| href.to_string());
                if url.starts_with("http") {
                    all.push((title, url));
                }
            }
        }
    }
    if all.is_empty() {
        let bing = format!(
            "https://www.bing.com/search?q={}",
            urlencoding::encode(query)
        );
        if let Some(html) = fetch_once(client, cfg, &bing, 3).await {
            let doc = Html::parse_document(&html);
            if let Ok(selector) = Selector::parse("li.b_algo h2 a") {
                for element in doc.select(&selector) {
                    let title = element.text().collect::<String>().trim().to_string();
                    let url = element.value().attr("href").unwrap_or_default().to_string();
                    if url.starts_with("http") {
                        all.push((title, url));
                    }
                }
            }
        }
    }
    all.truncate(10);
    all
}

pub fn dork(site: &str, term: &str) -> String {
    format!("site:{} \"{}\"", site, term)
}

pub fn term(seed: &Seed) -> &str {
    &seed.normalized
}

pub fn matches_any(source: &SourceSpec, kinds: &[String]) -> bool {
    source.inputs.iter().any(|input| kinds.contains(input))
}

pub async fn dork_sites(
    client: &Client,
    cfg: &Config,
    seeds: &[Seed],
    sites: &[(&str, &str)],
    category: &str,
) -> Vec<Finding> {
    let semaphore = Arc::new(Semaphore::new(cfg.max_concurrent.min(32)));
    let client = Arc::new(client.clone());
    let cfg = Arc::new(cfg.clone());
    let mut tasks = JoinSet::new();
    for seed in seeds {
        for (platform, site) in sites {
            let query = dork(site, term(seed));
            let seed = seed.clone();
            let platform = (*platform).to_string();
            let category = category.to_string();
            let client = client.clone();
            let cfg = cfg.clone();
            let semaphore = semaphore.clone();
            tasks.spawn(async move {
                let _permit = semaphore.acquire().await.unwrap();
                let source_id = format!(
                    "{}_{}",
                    category,
                    platform.to_lowercase().replace([' ', '.'], "_")
                );
                let mut out = Vec::new();
                for (title, url) in search_links(&client, &cfg, &query).await {
                    let mut finding = Finding::new(&source_id, &category)
                        .with_identifier(&seed.kind, &seed.normalized)
                        .with_url(&url, &title);
                    finding.platform = platform.clone();
                    finding.query = query.clone();
                    finding.confidence = 0.45;
                    out.push(finding);
                }
                out
            });
        }
    }
    let mut out = Vec::new();
    while let Some(result) = tasks.join_next().await {
        if let Ok(findings) = result {
            out.extend(findings);
        }
    }
    out
}

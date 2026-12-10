use std::time::Duration;

use reqwest::Client;
use scraper::{Html, Selector};
use tokio::time::sleep;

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
        .timeout(Duration::from_secs(cfg.request_timeout))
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
    if let Some(html) = fetch(client, cfg, &ddg).await {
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
        if let Some(html) = fetch(client, cfg, &bing).await {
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
    all.truncate(12);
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
    let mut out = Vec::new();
    for seed in seeds {
        for (platform, site) in sites {
            let query = dork(site, term(seed));
            for (title, url) in search_links(client, cfg, &query).await {
                let source_id = format!(
                    "{}_{}",
                    category,
                    platform.to_lowercase().replace([' ', '.'], "_")
                );
                let finding = Finding::new(&source_id, category)
                    .with_identifier(&seed.kind, &seed.normalized)
                    .with_url(&url, &title);
                let mut finding = finding;
                finding.platform = platform.to_string();
                finding.query = query.clone();
                finding.confidence = 0.45;
                out.push(finding);
            }
            sleep(Duration::from_millis(150)).await;
        }
    }
    out
}

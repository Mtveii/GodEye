use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

use reqwest::Client;
use scraper::{Html, Selector};
use tokio::{sync::Semaphore, task::JoinSet};

use crate::{
    config::Config,
    models::{Finding, Seed},
};

const CACHE_TTL: Duration = Duration::from_secs(600);
const MAX_HTTP_CACHE: usize = 2000;
const MAX_SEARCH_CACHE: usize = 500;

#[derive(Clone)]
pub struct CachedResponse {
    pub ok: bool,
    pub body: Vec<u8>,
    pub content_type: String,
    cached_at: Instant,
}

type HttpCache = Mutex<HashMap<String, CachedResponse>>;
static HTTP_CACHE: OnceLock<HttpCache> = OnceLock::new();

fn http_cache() -> &'static HttpCache {
    HTTP_CACHE.get_or_init(Default::default)
}

pub fn cached_body(url: &str) -> Option<String> {
    let cache = http_cache().lock().ok()?;
    let response = cache.get(url)?;
    if !response.ok || response.cached_at.elapsed() > CACHE_TTL {
        return None;
    }
    Some(String::from_utf8_lossy(&response.body).into_owned())
}

pub async fn fetch_raw(
    client: &Client,
    cfg: &Config,
    url: &str,
    seconds: u64,
) -> Option<CachedResponse> {
    if let Ok(cache) = http_cache().lock() {
        if let Some(hit) = cache.get(url) {
            if hit.cached_at.elapsed() <= CACHE_TTL {
                return Some(hit.clone());
            }
        }
    }
    let response = client
        .get(url)
        .header("User-Agent", &cfg.user_agent)
        .timeout(Duration::from_secs(seconds))
        .send()
        .await
        .ok()?;
    let ok = response.status().is_success();
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_string();
    let body = response.bytes().await.ok()?.to_vec();
    let cached = CachedResponse {
        ok,
        body,
        content_type,
        cached_at: Instant::now(),
    };
    if let Ok(mut cache) = http_cache().lock() {
        if cache.len() >= MAX_HTTP_CACHE {
            cache.retain(|_, v| v.cached_at.elapsed() <= CACHE_TTL);
            if cache.len() >= MAX_HTTP_CACHE {
                cache.clear();
            }
        }
        cache.insert(url.to_string(), cached.clone());
    }
    Some(cached)
}

pub async fn fetch_once(client: &Client, cfg: &Config, url: &str, seconds: u64) -> Option<String> {
    let cached = fetch_raw(client, cfg, url, seconds).await?;
    if !cached.ok {
        return None;
    }
    Some(String::from_utf8_lossy(&cached.body).into_owned())
}

pub async fn fetch_bytes(client: &Client, cfg: &Config, url: &str) -> Option<Vec<u8>> {
    let cached = fetch_raw(client, cfg, url, cfg.request_timeout).await?;
    if cached.ok {
        Some(cached.body)
    } else {
        None
    }
}

pub async fn exists(client: &Client, cfg: &Config, url: &str) -> bool {
    fetch_raw(client, cfg, url, cfg.request_timeout.min(4))
        .await
        .map(|cached| cached.ok)
        .unwrap_or(false)
}

type SearchResult = (String, String);
type SearchCache = Mutex<HashMap<String, (Instant, Vec<SearchResult>)>>;

static SEARCH_CACHE: OnceLock<SearchCache> = OnceLock::new();

fn search_cache() -> &'static SearchCache {
    SEARCH_CACHE.get_or_init(Default::default)
}

pub async fn search_links(client: &Client, cfg: &Config, query: &str) -> Vec<(String, String)> {
    if let Ok(cache) = search_cache().lock() {
        if let Some((cached_at, hit)) = cache.get(query) {
            if cached_at.elapsed() <= CACHE_TTL {
                return hit.clone();
            }
        }
    }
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
    if all.is_empty() && cfg.search_fallback {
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
    if let Ok(mut cache) = search_cache().lock() {
        if cache.len() >= MAX_SEARCH_CACHE {
            cache.retain(|_, (t, _)| t.elapsed() <= CACHE_TTL);
            if cache.len() >= MAX_SEARCH_CACHE {
                cache.clear();
            }
        }
        cache.insert(query.to_string(), (Instant::now(), all.clone()));
    }
    all
}

pub fn dork(site: &str, term: &str) -> String {
    format!("site:{} \"{}\"", site, term)
}

pub fn term(seed: &Seed) -> &str {
    &seed.normalized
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

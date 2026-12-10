use reqwest::Client;
use scraper::{Html, Selector};

use crate::{
    config::Config,
    models::{Finding, Seed},
    sources::SourceSpec,
};

use super::base;

pub async fn run(
    client: &Client,
    cfg: &Config,
    _sources: &[SourceSpec],
    seeds: &[Seed],
) -> Vec<Finding> {
    let mut out = Vec::new();
    for seed in seeds.iter().filter(|s| s.kind == "tg") {
        let url = format!("https://t.me/s/{}", seed.normalized);
        if let Some(html) = base::fetch(client, cfg, &url).await {
            let doc = Html::parse_document(&html);
            let mut title = String::new();
            if let Ok(selector) = Selector::parse("title") {
                if let Some(node) = doc.select(&selector).next() {
                    title = node.text().collect::<String>().trim().to_string();
                }
            }
            if !title.is_empty() {
                let mut finding = Finding::new("tme_public_preview", "telegram")
                    .with_identifier("tg", &seed.normalized)
                    .with_url(&url, &title);
                finding.platform = "Telegram".to_string();
                finding.confidence = 0.8;
                out.push(finding);
            }
        }
        let sites: &[(&str, &str)] = &[
            ("TGStat", "tgstat.com"),
            ("Telemetr", "telemetr.io"),
            ("tgfind", "tgfind.org"),
            ("Telegago", "cse.google.com"),
        ];
        out.extend(
            base::dork_sites(client, cfg, std::slice::from_ref(seed), sites, "telegram").await,
        );
    }
    out
}

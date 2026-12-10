use reqwest::Client;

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
    for seed in seeds {
        if !["name", "email", "phone", "domain", "username"].contains(&seed.kind.as_str()) {
            continue;
        }
        let query = base::dork("www.google.com", &seed.normalized);
        for (title, url) in base::search_links(client, cfg, &query).await {
            let mut finding = Finding::new("search_engine", "search")
                .with_identifier(&seed.kind, &seed.normalized)
                .with_url(&url, &title);
            finding.platform = "search".to_string();
            finding.query = query.clone();
            finding.confidence = 0.35;
            out.push(finding);
        }
    }
    out
}

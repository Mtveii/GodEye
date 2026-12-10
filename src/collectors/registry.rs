use std::sync::Arc;

use reqwest::Client;
use tokio::{sync::Semaphore, task::JoinSet};

use crate::{
    config::Config,
    models::{Finding, Seed},
    sources::SourceSpec,
};

use super::base;

pub async fn run(
    client: &Client,
    cfg: &Config,
    sources: &[SourceSpec],
    seeds: &[Seed],
) -> Vec<Finding> {
    let mut selected: Vec<SourceSpec> = sources
        .iter()
        .filter(|source| {
            source.enabled
                && source.access == "free"
                && source
                    .inputs
                    .iter()
                    .any(|input| seeds.iter().any(|seed| &seed.kind == input))
        })
        .cloned()
        .collect();
    selected.sort_by_key(|source| source.priority);
    selected.truncate(cfg.max_registry_dorks);

    let semaphore = Arc::new(Semaphore::new(cfg.max_concurrent));
    let client = Arc::new(client.clone());
    let cfg = Arc::new(cfg.clone());
    let mut tasks = JoinSet::new();
    for source in selected {
        for seed in seeds {
            if !["name", "email", "phone", "username", "domain"].contains(&seed.kind.as_str()) {
                continue;
            }
            let source = source.clone();
            let seed = seed.clone();
            let client = client.clone();
            let cfg = cfg.clone();
            let semaphore = semaphore.clone();
            tasks.spawn(async move {
                let _permit = semaphore.acquire().await.unwrap();
                let query = format!("\"{}\" \"{}\"", seed.normalized, source.name);
                let mut out = Vec::new();
                for (title, url) in base::search_links(&client, &cfg, &query).await {
                    let mut finding = Finding::new(&source.id, &source.category)
                        .with_identifier(&seed.kind, &seed.normalized)
                        .with_url(&url, &title);
                    finding.platform = source.name.clone();
                    finding.query = query.clone();
                    finding.confidence = 0.4;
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

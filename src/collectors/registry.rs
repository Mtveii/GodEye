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
    level: u8,
) -> Vec<Finding> {
    let max_priority = match level {
        1 => 2,
        2 => 4,
        _ => u32::MAX,
    };
    let max_sources = match level {
        1 => 8,
        2 => 20,
        _ => 40,
    };
    let max_launched = match level {
        1 => 16,
        2 => 40,
        _ => 80,
    };
    let mut selected: Vec<SourceSpec> = sources
        .iter()
        .filter(|source| {
            source.enabled
                && source.priority <= max_priority
                && source.access == "free"
                && source.inputs.iter().any(|input| {
                    seeds.iter().any(|seed| {
                        &seed.kind == input || (input == "username" && seed.kind == "tg")
                    })
                })
        })
        .cloned()
        .collect();
    selected.sort_by_key(|source| source.priority);
    selected.truncate(cfg.max_registry_dorks.min(max_sources));

    let semaphore = Arc::new(Semaphore::new(cfg.max_concurrent));
    let client = Arc::new(client.clone());
    let cfg = Arc::new(cfg.clone());
    let mut tasks = JoinSet::new();
    let mut launched = 0usize;
    for source in selected {
        for seed in seeds {
            if !["name", "email", "phone", "username", "tg", "domain"].contains(&seed.kind.as_str())
            {
                continue;
            }
            let mut queries = vec![format!("\"{}\" \"{}\"", seed.normalized, source.name)];
            if seed.kind == "tg" {
                queries.push(format!("\"@{}\" \"{}\"", seed.normalized, source.name));
                queries.push(format!("t.me/{} \"{}\"", seed.normalized, source.name));
            } else {
                queries.push(format!(
                    "\"{}\" \"{}\" контакт",
                    seed.normalized, source.name
                ));
            }
            queries.truncate(match level {
                1 => 1,
                2 => 1,
                _ => 2,
            });
            for query in queries {
                if launched >= max_launched {
                    break;
                }
                launched += 1;
                let source = source.clone();
                let seed = seed.clone();
                let client = client.clone();
                let cfg = cfg.clone();
                let semaphore = semaphore.clone();
                tasks.spawn(async move {
                    let _permit = semaphore.acquire().await.unwrap();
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
    }
    let mut out = Vec::new();
    while let Some(result) = tasks.join_next().await {
        if let Ok(findings) = result {
            out.extend(findings);
        }
    }
    out
}

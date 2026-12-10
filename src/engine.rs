use std::{collections::HashMap, sync::Arc};

use reqwest::Client;
use tokio::{sync::Semaphore, task::JoinSet};

use crate::{
    collectors,
    config::Config,
    correlator, face,
    models::{Finding, Report, Seed},
    normalize,
    sources::{self, SourceSpec},
    verifier,
};

pub fn min_confidence(level: u8) -> f64 {
    match level {
        1 => 0.75,
        2 => 0.35,
        _ => 0.05,
    }
}

pub async fn scan(
    cfg: &Config,
    client: Client,
    source_list: Vec<SourceSpec>,
    seeds: Vec<Seed>,
    reference: Option<Vec<u8>>,
    level: u8,
) -> Report {
    let kinds: Vec<String> = seeds.iter().map(|s| s.kind.clone()).collect();
    let mut report = Report::new(seeds.clone(), level);
    let mut available: Vec<SourceSpec> = Vec::new();
    let mut grouped: HashMap<String, Vec<SourceSpec>> = HashMap::new();
    for source in source_list {
        if let Some(reason) = sources::skip_reason(&source, cfg) {
            report.sources_skipped.insert(source.id.clone(), reason);
            continue;
        }
        if !sources::matches(&source, &kinds) {
            continue;
        }
        report.sources_checked.push(source.id.clone());
        grouped
            .entry(source.collector.clone())
            .or_default()
            .push(source.clone());
        available.push(source);
    }
    let cfg = Arc::new(cfg.clone());
    let client = Arc::new(client);
    let seeds = Arc::new(seeds);
    tracing::debug!("collectors: {:?}", grouped.keys().collect::<Vec<_>>());
    let semaphore = Arc::new(Semaphore::new(cfg.max_concurrent));
    let mut tasks = JoinSet::new();
    for (collector, group) in grouped {
        let cfg = cfg.clone();
        let client = client.clone();
        let seeds = seeds.clone();
        let semaphore = semaphore.clone();
        tasks.spawn(async move {
            let _permit = semaphore.acquire().await.unwrap();
            collectors::dispatch(&collector, &client, &cfg, &group, &seeds).await
        });
    }
    while let Some(result) = tasks.join_next().await {
        match result {
            Ok(findings) => report.findings.extend(findings),
            Err(error) => report.warnings.push(format!("collector error: {}", error)),
        }
    }
    report
        .findings
        .extend(collectors::registry::run(&client, &cfg, &available, &seeds, level).await);

    if cfg.face_match_enabled {
        match reference.as_deref() {
            None => report
                .warnings
                .push("FACE_MATCH_ENABLED включён, но эталонное фото не прислано".to_string()),
            Some(reference) => {
                let mut urls: Vec<String> = Vec::new();
                for finding in &report.findings {
                    if finding.platform == "Gravatar" && finding.url.starts_with("http") {
                        urls.push(finding.url.clone());
                    }
                    if finding.source_id == "tme_avatar" && finding.url.starts_with("http") {
                        urls.push(finding.url.clone());
                    }
                    if finding.platform == "GitHub" {
                        if let Some(name) =
                            finding.identifiers.get("username").and_then(|v| v.first())
                        {
                            urls.push(format!("https://github.com/{}.png", name));
                        }
                    }
                }
                urls.sort();
                urls.dedup();
                for url in urls.into_iter().take(12) {
                    if let Some(bytes) = collectors::base::fetch_bytes(&client, &cfg, &url).await {
                        if face::is_match(reference, &bytes, cfg.face_match_threshold) {
                            let mut finding = Finding::new("face_match", "image")
                                .with_identifier("photo_sha256", &normalize::sha256_hex(reference));
                            finding.platform = "face match".to_string();
                            finding.url = url;
                            finding.snippet =
                                "Аватар совпал с эталонным фото по perceptual hash".to_string();
                            finding.confidence = 0.9;
                            report.findings.push(finding);
                        }
                    }
                }
            }
        }
    }

    let (verified, dropped) = verifier::verify(&client, &cfg, report.findings).await;
    report.findings = verified;
    if dropped > 0 {
        report.warnings.push(format!(
            "Отброшено нерабочих или «не найдено» ссылок: {}",
            dropped
        ));
    }
    let minimum = min_confidence(level);
    report
        .findings
        .retain(|finding| finding.confidence >= minimum);
    report.findings.sort_by(|a, b| {
        b.confidence
            .partial_cmp(&a.confidence)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    report.candidates = correlator::merge(report.findings.clone());
    if report.candidates.is_empty() {
        report.warnings.push(
            "Найдено мало пересекающихся идентификаторов: проверьте источники вручную".to_string(),
        );
    }
    report
}

pub fn load_sources(cfg: &Config) -> anyhow::Result<Vec<SourceSpec>> {
    sources::load(&cfg.sources_path)
}

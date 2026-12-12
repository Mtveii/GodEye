use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use reqwest::Client;
use tokio::{sync::Semaphore, task::JoinSet, time::timeout};

use crate::{
    collectors,
    config::Config,
    correlator, face,
    models::{Finding, Report, Seed},
    normalize, profiler,
    sources::{self, SourceSpec},
    verifier,
};

pub fn min_confidence(level: u8) -> f64 {
    match level {
        1 => 0.85,
        2 => 0.5,
        _ => 0.1,
    }
}

pub fn dedupe_by_resource(findings: Vec<Finding>) -> Vec<Finding> {
    let mut best: HashMap<String, Finding> = HashMap::new();
    for finding in findings {
        let resource = if finding.platform.is_empty()
            || ["search", "phone hint", "registration hint"].contains(&finding.platform.as_str())
        {
            finding.source_id.clone()
        } else {
            finding.platform.to_lowercase()
        };
        let replace = best
            .get(&resource)
            .map(|current| finding.confidence > current.confidence)
            .unwrap_or(true);
        if replace {
            best.insert(resource, finding);
        }
    }
    let mut out: Vec<Finding> = best.into_values().collect();
    out.sort_by(|a, b| {
        b.confidence
            .partial_cmp(&a.confidence)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

pub async fn scan(
    cfg: &Config,
    client: Client,
    source_list: Vec<SourceSpec>,
    seeds: Vec<Seed>,
    reference: Option<Vec<u8>>,
    level: u8,
) -> Report {
    let started = Instant::now();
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

    let mut scan_cfg = cfg.clone();
    scan_cfg.search_level = level;
    let cfg = Arc::new(scan_cfg);
    let client = Arc::new(client);
    let seeds = Arc::new(seeds);
    let collected: Arc<Mutex<Vec<Finding>>> = Arc::new(Mutex::new(Vec::new()));
    let errors: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    tracing::debug!("collectors: {:?}", grouped.keys().collect::<Vec<_>>());

    let collection = async {
        let semaphore = Arc::new(Semaphore::new(cfg.max_concurrent));
        let mut tasks = JoinSet::new();
        for (collector, group) in grouped {
            let cfg = cfg.clone();
            let client = client.clone();
            let seeds = seeds.clone();
            let semaphore = semaphore.clone();
            let collected = collected.clone();
            tasks.spawn(async move {
                let _permit = semaphore.acquire().await.unwrap();
                let started = Instant::now();
                let findings =
                    collectors::dispatch(&collector, &client, &cfg, &group, &seeds).await;
                tracing::info!(
                    "collector {}: {:?}, {} findings",
                    collector,
                    started.elapsed(),
                    findings.len()
                );
                if let Ok(mut guard) = collected.lock() {
                    guard.extend(findings);
                }
            });
        }
        let registry_client = client.clone();
        let registry_cfg = cfg.clone();
        let registry_seeds = seeds.clone();
        let registry_collected = collected.clone();
        let registry_semaphore = semaphore.clone();
        tasks.spawn(async move {
            let _permit = registry_semaphore.acquire().await.unwrap();
            let started = Instant::now();
            let registry = collectors::registry::run(
                &registry_client,
                &registry_cfg,
                &available,
                &registry_seeds,
                level,
            )
            .await;
            tracing::info!(
                "registry: {:?}, {} findings",
                started.elapsed(),
                registry.len()
            );
            if let Ok(mut guard) = registry_collected.lock() {
                guard.extend(registry);
            }
        });
        while let Some(result) = tasks.join_next().await {
            if let Err(error) = result {
                if let Ok(mut guard) = errors.lock() {
                    guard.push(format!("collector error: {}", error));
                }
            }
        }
    };

    if timeout(Duration::from_secs(cfg.scan_timeout_secs), collection)
        .await
        .is_err()
    {
        report
            .warnings
            .push("превышен лимит времени: часть источников не опрошена".to_string());
    }
    if let Ok(guard) = errors.lock() {
        report.warnings.extend(guard.iter().cloned());
    }
    let mut findings = collected
        .lock()
        .map(|mut guard| std::mem::take(&mut *guard))
        .unwrap_or_default();

    let minimum = min_confidence(level);
    findings.retain(|finding| finding.confidence >= minimum);

    let verify_started = Instant::now();
    let (verified, dropped) = verifier::verify(&client, &cfg, findings).await;
    tracing::info!(
        "verification: {:?}, {} verified, {} dropped",
        verify_started.elapsed(),
        verified.len(),
        dropped
    );
    if dropped > 0 {
        report.warnings.push(format!(
            "Отброшено нерабочих или «не найдено» ссылок: {}",
            dropped
        ));
    }
    report.findings = verified;

    if cfg.face_match_enabled {
        if let Some(reference) = reference.as_deref() {
            let mut urls: Vec<String> = Vec::new();
            for finding in &report.findings {
                if finding.platform == "Gravatar" && finding.url.starts_with("http") {
                    urls.push(finding.url.clone());
                }
                if finding.source_id == "tme_avatar" && finding.url.starts_with("http") {
                    urls.push(finding.url.clone());
                }
                if finding.platform == "GitHub" {
                    if let Some(name) = finding.identifiers.get("username").and_then(|v| v.first())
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
        } else {
            report
                .warnings
                .push("FACE_MATCH_ENABLED включён, но эталонное фото не прислано".to_string());
        }
    }

    let mut chain = profiler::expand_chain(&client, &cfg, &report.findings, &report.seeds).await;
    chain.retain(|finding| finding.confidence >= minimum);
    if !chain.is_empty() {
        tracing::info!("chain expansion: {} linked pages", chain.len());
        report.findings.extend(chain);
    }
    report.findings = dedupe_by_resource(report.findings);
    report
        .findings
        .retain(|finding| finding.confidence >= minimum);
    report.findings.sort_by(|a, b| {
        b.confidence
            .partial_cmp(&a.confidence)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    report.candidates = correlator::merge(report.findings.clone());
    report.profile = profiler::build_profile(&report.findings, &report.candidates, &report.seeds);
    if report.candidates.is_empty() {
        report.warnings.push(
            "Найдено мало пересекающихся идентификаторов: проверьте источники вручную".to_string(),
        );
    }
    report
        .warnings
        .push(format!("время сканирования: {:?}", started.elapsed()));
    report
}

pub fn load_sources(cfg: &Config) -> anyhow::Result<Vec<SourceSpec>> {
    sources::load(&cfg.sources_path)
}

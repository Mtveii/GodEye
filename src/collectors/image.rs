use reqwest::Client;

use crate::{
    config::Config,
    models::{Finding, Seed},
    sources::SourceSpec,
};

pub async fn run(
    _client: &Client,
    _cfg: &Config,
    _sources: &[SourceSpec],
    seeds: &[Seed],
) -> Vec<Finding> {
    let mut out = Vec::new();
    for seed in seeds.iter().filter(|s| s.kind == "photo") {
        let mut finding = Finding::new("image_reverse_search", "image")
            .with_identifier("photo_sha256", &seed.normalized);
        finding.platform = "reverse image".to_string();
        finding.url = "https://yandex.com/images/".to_string();
        finding.snippet = format!(
            "Обратный поиск по картинке требует ручной загрузки файла. SHA256: {}",
            &seed.normalized[..16.min(seed.normalized.len())]
        );
        finding.confidence = 0.1;
        out.push(finding);
    }
    out
}

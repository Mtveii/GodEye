use reqwest::Client;

use crate::{
    config::Config,
    models::{Finding, Seed},
    sources::SourceSpec,
};

use super::base;

const CODE_SITES: &[(&str, &str)] = &[
    ("GitHub", "github.com"),
    ("GitLab", "gitlab.com"),
    ("StackOverflow", "stackoverflow.com"),
    ("npm", "npmjs.com"),
    ("PyPI", "pypi.org"),
    ("Gists", "gist.github.com"),
];

pub async fn run(
    client: &Client,
    cfg: &Config,
    _sources: &[SourceSpec],
    seeds: &[Seed],
) -> Vec<Finding> {
    let mut out = Vec::new();
    for seed in seeds.iter().filter(|s| s.kind == "domain") {
        let url = format!("https://rdap.org/domain/{}", seed.normalized);
        if let Some(body) = base::fetch_once(client, cfg, &url, 4).await {
            let snippet: String = body.chars().take(400).collect();
            let mut finding = Finding::new("rdap", "infra")
                .with_identifier("domain", &seed.normalized)
                .with_url(&url, &snippet);
            finding.platform = "RDAP".to_string();
            finding.confidence = 0.7;
            out.push(finding);
        }
        let crt = format!("https://crt.sh/?q=%25.{}&output=json", seed.normalized);
        if let Some(body) = base::fetch_once(client, cfg, &crt, 4).await {
            let mut finding = Finding::new("crtsh", "infra")
                .with_identifier("domain", &seed.normalized)
                .with_url(&crt, &format!("certificates: {}", body.len()));
            finding.platform = "crt.sh".to_string();
            finding.confidence = 0.6;
            out.push(finding);
        }
    }
    for seed in seeds.iter().filter(|s| s.kind == "ip") {
        let url = format!("https://ipinfo.io/{}/json", seed.normalized);
        if let Some(body) = base::fetch_once(client, cfg, &url, 4).await {
            let mut finding = Finding::new("ipinfo", "infra")
                .with_identifier("ip", &seed.normalized)
                .with_url(&url, &body);
            finding.platform = "ipinfo.io".to_string();
            finding.confidence = 0.7;
            out.push(finding);
        }
    }
    let emails: Vec<Seed> = seeds
        .iter()
        .filter(|s| s.kind == "email")
        .cloned()
        .collect();
    out.extend(base::dork_sites(client, cfg, &emails, CODE_SITES, "code").await);
    out
}

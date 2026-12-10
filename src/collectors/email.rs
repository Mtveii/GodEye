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
    for seed in seeds.iter().filter(|s| s.kind == "email") {
        let hash = super::super::normalize::md5_hex(seed.normalized.as_bytes());
        let url = format!("https://www.gravatar.com/avatar/{}?d=404&s=200", hash);
        if base::exists(client, cfg, &url).await {
            let mut finding = Finding::new("gravatar", "email")
                .with_identifier("email", &seed.normalized)
                .with_url(&url, "Gravatar avatar found");
            finding.platform = "Gravatar".to_string();
            finding.confidence = 0.7;
            out.push(finding);
        }
        let sites: &[(&str, &str)] = &[
            ("GitHub", "github.com"),
            ("GitLab", "gitlab.com"),
            ("Pastebin", "pastebin.com"),
            ("StackOverflow", "stackoverflow.com"),
            ("Holehe", "holehe.com"),
        ];
        out.extend(base::dork_sites(client, cfg, std::slice::from_ref(seed), sites, "email").await);
    }
    out
}

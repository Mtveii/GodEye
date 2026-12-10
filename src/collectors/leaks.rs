use reqwest::Client;

use crate::{
    config::Config,
    models::{Finding, Seed},
    sources::SourceSpec,
};

use super::base;

const PASTE_SITES: &[(&str, &str)] = &[
    ("Pastebin", "pastebin.com"),
    ("GitHub Gists", "gist.github.com"),
    ("GitLab Snippets", "gitlab.com/-/snippets"),
    ("Rentry", "rentry.co"),
    ("JustPaste", "justpaste.it"),
];

pub async fn run(
    client: &Client,
    cfg: &Config,
    _sources: &[SourceSpec],
    seeds: &[Seed],
) -> Vec<Finding> {
    let useful: Vec<Seed> = seeds
        .iter()
        .filter(|s| ["email", "phone", "name", "username", "domain"].contains(&s.kind.as_str()))
        .cloned()
        .collect();
    let mut out = base::dork_sites(client, cfg, &useful, PASTE_SITES, "leaks").await;
    if cfg.tor_enabled {
        let mut finding = Finding::new("tor_search", "leaks");
        finding.platform = "Tor".to_string();
        finding.snippet =
            "Tor-поиск включён, но требует локальный proxy и ручной проверки".to_string();
        finding.confidence = 0.05;
        out.push(finding);
    }
    out
}

use reqwest::Client;

use crate::{
    config::Config,
    models::{Finding, Seed},
    sources::SourceSpec,
};

use super::base;

const SITES: &[(&str, &str)] = &[
    ("VK", "vk.com"),
    ("OK", "ok.ru"),
    ("Instagram", "instagram.com"),
    ("Facebook", "facebook.com"),
    ("X", "x.com"),
    ("LinkedIn", "linkedin.com"),
    ("YouTube", "youtube.com"),
    ("TikTok", "tiktok.com"),
    ("Reddit", "reddit.com"),
    ("Steam", "steamcommunity.com"),
    ("Twitch", "twitch.tv"),
    ("SoundCloud", "soundcloud.com"),
    ("GitHub", "github.com"),
    ("Telegram", "t.me"),
];

pub async fn run(
    client: &Client,
    cfg: &Config,
    _sources: &[SourceSpec],
    seeds: &[Seed],
) -> Vec<Finding> {
    let useful: Vec<Seed> = seeds
        .iter()
        .filter(|s| ["name", "username", "tg", "email", "phone"].contains(&s.kind.as_str()))
        .cloned()
        .collect();
    base::dork_sites(client, cfg, &useful, SITES, "social").await
}

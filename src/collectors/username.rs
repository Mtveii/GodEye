use reqwest::Client;

use crate::{
    config::Config,
    models::{Finding, Seed},
    sources::SourceSpec,
};

use super::base;

const SITES: &[(&str, &str)] = &[
    ("GitHub", "https://github.com/{}"),
    ("GitLab", "https://gitlab.com/{}"),
    ("Bitbucket", "https://bitbucket.org/{}"),
    ("X", "https://x.com/{}"),
    ("Instagram", "https://instagram.com/{}"),
    ("VK", "https://vk.com/{}"),
    ("Telegram", "https://t.me/{}"),
    ("YouTube", "https://youtube.com/@{}"),
    ("Twitch", "https://twitch.tv/{}"),
    ("Steam", "https://steamcommunity.com/id/{}"),
    ("Reddit", "https://reddit.com/user/{}"),
    ("LinkedIn", "https://linkedin.com/in/{}"),
    ("SoundCloud", "https://soundcloud.com/{}"),
    ("Spotify", "https://open.spotify.com/user/{}"),
    ("Behance", "https://behance.net/{}"),
    ("Dribbble", "https://dribbble.com/{}"),
    ("Pinterest", "https://pinterest.com/{}"),
    ("TikTok", "https://tiktok.com/@{}"),
    ("Medium", "https://medium.com/@{}"),
    ("HackerOne", "https://hackerone.com/{}"),
    ("Kaggle", "https://kaggle.com/{}"),
    ("Codeforces", "https://codeforces.com/profile/{}"),
];

pub async fn run(
    client: &Client,
    cfg: &Config,
    _sources: &[SourceSpec],
    seeds: &[Seed],
) -> Vec<Finding> {
    let mut out = Vec::new();
    for seed in seeds
        .iter()
        .filter(|s| s.kind == "username" || s.kind == "tg")
    {
        let name = &seed.normalized;
        for (platform, pattern) in SITES {
            let url = pattern.replace("{}", name);
            if base::exists(client, cfg, &url).await {
                let mut finding = Finding::new("site_username", "username")
                    .with_identifier("username", name)
                    .with_url(&url, &format!("{} profile", platform));
                finding.platform = platform.to_string();
                finding.query = name.clone();
                finding.confidence = 0.85;
                out.push(finding);
            }
        }
    }
    out
}

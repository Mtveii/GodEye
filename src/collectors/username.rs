use std::{sync::Arc, time::Duration};

use reqwest::Client;
use tokio::{sync::Semaphore, task::JoinSet};

use crate::{
    config::Config,
    models::{Finding, Seed},
    sources::SourceSpec,
};

const SITES: &[(&str, &str)] = &[
    ("GitHub", "https://github.com/{}"),
    ("GitHub Gists", "https://gist.github.com/{}"),
    ("GitLab", "https://gitlab.com/{}"),
    ("Bitbucket", "https://bitbucket.org/{}"),
    ("Codeberg", "https://codeberg.org/{}"),
    ("SourceHut", "https://sr.ht/~{}"),
    ("X", "https://x.com/{}"),
    ("Twitter", "https://twitter.com/{}"),
    ("Instagram", "https://instagram.com/{}"),
    ("VK", "https://vk.com/{}"),
    ("OK", "https://ok.ru/{}"),
    ("Telegram", "https://t.me/{}"),
    ("YouTube", "https://youtube.com/@{}"),
    ("Twitch", "https://twitch.tv/{}"),
    ("Kick", "https://kick.com/{}"),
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
    ("Bugcrowd", "https://bugcrowd.com/{}"),
    ("Kaggle", "https://kaggle.com/{}"),
    ("Codeforces", "https://codeforces.com/profile/{}"),
    ("LeetCode", "https://leetcode.com/u/{}"),
    ("Topcoder", "https://topcoder.com/members/{}"),
    ("HackerRank", "https://hackerrank.com/{}"),
    ("AskFM", "https://ask.fm/{}"),
    ("LiveJournal", "https://{}.livejournal.com"),
    ("Habr", "https://habr.com/users/{}/"),
    ("Flickr", "https://flickr.com/photos/{}"),
    ("DeviantArt", "https://deviantart.com/{}"),
    ("ArtStation", "https://artstation.com/{}"),
    ("Wattpad", "https://wattpad.com/user/{}"),
    ("Goodreads", "https://goodreads.com/{}"),
    ("Letterboxd", "https://letterboxd.com/{}"),
    ("IMDb", "https://imdb.com/user/{}"),
    ("MyAnimeList", "https://myanimelist.net/profile/{}"),
    ("Last.fm", "https://last.fm/user/{}"),
    ("Bandcamp", "https://bandcamp.com/{}"),
    ("Patreon", "https://patreon.com/{}"),
    ("Ko-fi", "https://ko-fi.com/{}"),
    ("Boosty", "https://boosty.to/{}"),
    ("DonationAlerts", "https://donationalerts.com/r/{}"),
    ("Odysee", "https://odysee.com/@{}"),
    ("Rumble", "https://rumble.com/c/{}"),
    ("Dailymotion", "https://dailymotion.com/{}"),
    ("Vimeo", "https://vimeo.com/{}"),
    ("Snapchat", "https://snapchat.com/add/{}"),
    ("WeChat", "https://wechat.com/{}"),
    ("Line", "https://line.me/ti/p/~{}"),
    ("KakaoTalk", "https://kakao.com/{}"),
    ("QQ", "https://qq.com/{}"),
    ("Weibo", "https://weibo.com/{}"),
    ("Zhihu", "https://zhihu.com/people/{}"),
    ("Bilibili", "https://space.bilibili.com/{}"),
    ("Naver", "https://naver.com/{}"),
    ("Mastodon", "https://mastodon.social/@{}"),
    ("Bluesky", "https://bsky.app/profile/{}.bsky.social"),
    ("Threads", "https://threads.net/@{}"),
    ("Truth Social", "https://truthsocial.com/@{}"),
    ("Gab", "https://gab.com/{}"),
    ("Minds", "https://minds.com/{}"),
    ("Mail.ru", "https://my.mail.ru/mail/{}"),
    ("Yandex", "https://ya.ru/{}"),
    ("Avito", "https://avito.ru/{}"),
    ("YouDo", "https://youdo.com/users/{}"),
    ("Profi.ru", "https://profi.ru/profile/{}"),
    ("Kwork", "https://kwork.ru/user/{}"),
    ("FL.ru", "https://fl.ru/users/{}"),
    ("Freelance.ru", "https://freelance.ru/user/{}"),
    ("HH.ru", "https://hh.ru/resume/{}"),
    ("SuperJob", "https://superjob.ru/resume/{}"),
    ("2GIS", "https://2gis.ru/{}"),
    ("Strava", "https://strava.com/athletes/{}"),
    ("Garmin Connect", "https://connect.garmin.com/{}"),
    ("Komoot", "https://komoot.com/user/{}"),
    ("Wikiloc", "https://wikiloc.com/user/{}"),
    ("AllTrails", "https://alltrails.com/members/{}"),
    ("MapMyRun", "https://mapmyrun.com/user/{}"),
    ("Foursquare", "https://foursquare.com/{}"),
    ("TripAdvisor", "https://tripadvisor.com/Profile/{}"),
    ("Airbnb", "https://airbnb.com/users/show/{}"),
    ("Couchsurfing", "https://couchsurfing.com/people/{}"),
    ("Badoo", "https://badoo.com/{}"),
    ("Mamba", "https://mamba.ru/{}"),
    ("LovePlanet", "https://loveplanet.ru/{}"),
    ("Epic Games", "https://epicgames.com/{}"),
    ("Battle.net", "https://battle.net/{}"),
    ("Xbox", "https://xbox.com/{}"),
    ("PlayStation", "https://playstation.com/{}"),
    ("Roblox", "https://roblox.com/users/{}/profile"),
    ("Minecraft", "https://minecraft.net/{}"),
    ("OpenStreetMap", "https://openstreetmap.org/user/{}"),
    ("Wikimedia", "https://wikimedia.org/wiki/User:{}"),
    ("Wikipedia", "https://en.wikipedia.org/wiki/User:{}"),
    ("ORCID", "https://orcid.org/{}"),
    (
        "Google Scholar",
        "https://scholar.google.com/citations?user={}",
    ),
    ("ResearchGate", "https://researchgate.net/profile/{}"),
    ("Academia.edu", "https://academia.edu/{}"),
    ("arXiv", "https://arxiv.org/a/{}.html"),
    ("PubMed", "https://pubmed.ncbi.nlm.nih.gov/?term={}"),
    ("Semantic Scholar", "https://semanticscholar.org/author/{}"),
    ("npm", "https://npmjs.com/~{}"),
    ("PyPI", "https://pypi.org/user/{}/"),
    ("crates.io", "https://crates.io/users/{}"),
    ("Docker Hub", "https://hub.docker.com/u/{}"),
    ("Packagist", "https://packagist.org/users/{}"),
    ("NuGet", "https://nuget.org/profiles/{}"),
    ("Hacker News", "https://news.ycombinator.com/user?id={}"),
    ("Stack Exchange", "https://stackexchange.com/users/{}"),
];

const TRUSTED: &[&str] = &[
    "GitHub",
    "GitLab",
    "X",
    "Instagram",
    "VK",
    "Telegram",
    "YouTube",
    "LinkedIn",
    "Steam",
    "Reddit",
    "Twitch",
    "SoundCloud",
    "Medium",
    "ORCID",
    "Google Scholar",
    "Kaggle",
    "HackerOne",
    "Stack Exchange",
];

async fn exists_fast(client: &Client, url: &str, name: &str) -> bool {
    match client.get(url).timeout(Duration::from_secs(2)).send().await {
        Ok(response) if response.status().is_success() => match response.text().await {
            Ok(body) => body.to_lowercase().contains(&name.to_lowercase()),
            Err(_) => false,
        },
        Ok(_) => false,
        Err(_) => false,
    }
}

pub async fn run(
    client: &Client,
    cfg: &Config,
    _sources: &[SourceSpec],
    seeds: &[Seed],
) -> Vec<Finding> {
    let names: Vec<String> = seeds
        .iter()
        .filter(|seed| seed.kind == "username" || seed.kind == "tg")
        .map(|seed| seed.normalized.clone())
        .collect();
    if names.is_empty() {
        return Vec::new();
    }
    let semaphore = Arc::new(Semaphore::new(cfg.max_concurrent));
    let client = Arc::new(client.clone());
    let mut tasks = JoinSet::new();
    for name in names {
        for (platform, pattern) in SITES {
            if cfg.search_level == 1 && !TRUSTED.contains(platform) {
                continue;
            }
            let name = name.clone();
            let url = pattern.replace("{}", &name);
            let client = client.clone();
            let semaphore = semaphore.clone();
            tasks.spawn(async move {
                let _permit = semaphore.acquire().await.unwrap();
                if exists_fast(&client, &url, &name).await {
                    let source_id = format!(
                        "site_{}",
                        platform.to_lowercase().replace([' ', '.', '/'], "_")
                    );
                    let mut finding = Finding::new(&source_id, "username")
                        .with_identifier("username", &name)
                        .with_url(&url, &format!("{} profile", platform));
                    finding.platform = platform.to_string();
                    finding.query = name;
                    finding.confidence = if TRUSTED.contains(platform) { 0.9 } else { 0.6 };
                    Some(finding)
                } else {
                    None
                }
            });
        }
    }
    let mut out = Vec::new();
    while let Some(result) = tasks.join_next().await {
        if let Ok(Some(finding)) = result {
            out.push(finding);
        }
    }
    out
}

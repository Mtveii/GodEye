use reqwest::Client;
use scraper::{Html, Selector};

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
    for seed in seeds.iter().filter(|seed| seed.kind == "tg") {
        let name = &seed.normalized;
        let preview_url = format!("https://t.me/s/{}", name);
        if let Some(html) = base::fetch(client, cfg, &preview_url).await {
            tracing::debug!("telegram preview {}: {} bytes", name, html.len());
            let doc = Html::parse_document(&html);
            let title = select_text(&doc, "title");
            let mut description = meta(&doc, "name", "description");
            if description.is_empty() {
                description = meta(&doc, "property", "og:description");
            }
            let avatar = meta(&doc, "property", "og:image");
            let mut snippet = String::new();
            if !title.is_empty() {
                snippet.push_str(&title);
            }
            if !description.is_empty() {
                if !snippet.is_empty() {
                    snippet.push(' ');
                }
                snippet.push_str(&description);
            }
            if !snippet.is_empty() {
                let mut finding = Finding::new("tme_public_preview", "telegram")
                    .with_identifier("tg", name)
                    .with_url(&preview_url, &snippet);
                finding.platform = "Telegram".to_string();
                finding.confidence = 0.85;
                out.push(finding);
            }
            if !avatar.is_empty() && avatar.starts_with("http") {
                let mut finding = Finding::new("tme_avatar", "telegram")
                    .with_identifier("tg", name)
                    .with_identifier("photo_url", &avatar)
                    .with_url(&avatar, "Аватар публичного профиля Telegram");
                finding.platform = "Telegram".to_string();
                finding.confidence = 0.7;
                out.push(finding);
            }
            let dates = dates(&doc);
            if let Some(first) = dates.first() {
                let mut finding = Finding::new("tme_first_post", "telegram")
                    .with_identifier("tg", name)
                    .with_url(
                        &preview_url,
                        &format!("Первая найденная публикация: {}", first),
                    );
                finding.platform = "Telegram activity".to_string();
                finding.snippet = format!(
                    "Первая публикация в открытом превью: {} (не является датой регистрации аккаунта)",
                    first
                );
                finding.confidence = 0.5;
                out.push(finding);
            }
            if let Some(last) = dates.last() {
                let mut finding = Finding::new("tme_last_post", "telegram")
                    .with_identifier("tg", name)
                    .with_url(&preview_url, &format!("Последняя публикация: {}", last));
                finding.platform = "Telegram activity".to_string();
                finding.snippet = format!("Последняя публикация в открытом превью: {}", last);
                finding.confidence = 0.5;
                out.push(finding);
            }
        }

        for (platform, url) in [
            ("TGStat", format!("https://tgstat.ru/channel/@{}", name)),
            (
                "Telemetr",
                format!("https://telemetr.io/en/channels/{}", name),
            ),
        ] {
            if let Some(html) = base::fetch(client, cfg, &url).await {
                let doc = Html::parse_document(&html);
                let body = Selector::parse("body").unwrap();
                let text = doc
                    .select(&body)
                    .next()
                    .map(|node| node.text().collect::<Vec<_>>().join(" "))
                    .unwrap_or_default();
                let snippet: String = text.chars().take(600).collect();
                let mut finding =
                    Finding::new(&format!("index_{}", platform.to_lowercase()), "telegram")
                        .with_identifier("tg", name)
                        .with_url(&url, &snippet);
                finding.platform = platform.to_string();
                finding.confidence = 0.4;
                out.push(finding);
                for phone in phones(&text) {
                    let mut finding =
                        Finding::new(&format!("phone_{}", platform.to_lowercase()), "telegram")
                            .with_identifier("tg", name)
                            .with_identifier("phone", &phone)
                            .with_url(&url, &format!("Упомянут номер {}", phone));
                    finding.platform = platform.to_string();
                    finding.snippet =
                        "Номер из публичной страницы — требует ручной проверки".to_string();
                    finding.confidence = 0.25;
                    out.push(finding);
                }
            }
        }

        for query in [
            format!("\"@{}\" \"дата регистрации\"", name),
            format!("\"@{}\" \"номер телефона\"", name),
            format!("\"@{}\" telegram", name),
            format!("site:tgstat.ru \"@{}\"", name),
            format!("site:telemetr.io \"{}\"", name),
            format!("site:t.me \"{}\"", name),
        ] {
            for (title, url) in base::search_links(client, cfg, &query).await {
                let mut finding = Finding::new("telegram_search", "telegram")
                    .with_identifier("tg", name)
                    .with_url(&url, &title);
                finding.platform = "search".to_string();
                finding.query = query.clone();
                finding.confidence = 0.35;
                out.push(finding);
                let lower = title.to_lowercase();
                if lower.contains("регистрац")
                    || lower.contains("создан")
                    || lower.contains("registration")
                {
                    let mut hint = Finding::new("registration_hint", "telegram")
                        .with_identifier("tg", name)
                        .with_url(&url, &title);
                    hint.platform = "registration hint".to_string();
                    hint.snippet =
                        "Упоминание даты регистрации/создания в поисковом индексе — требует проверки"
                            .to_string();
                    hint.confidence = 0.3;
                    out.push(hint);
                }
                for phone in phones(&title) {
                    let mut hint = Finding::new("phone_search", "telegram")
                        .with_identifier("tg", name)
                        .with_identifier("phone", &phone)
                        .with_url(&url, &title);
                    hint.platform = "phone hint".to_string();
                    hint.snippet =
                        "Номер из поискового индекса — требует ручной проверки".to_string();
                    hint.confidence = 0.25;
                    out.push(hint);
                }
            }
        }
    }
    out
}

fn select_text(doc: &Html, selector: &str) -> String {
    Selector::parse(selector)
        .ok()
        .and_then(|selector| doc.select(&selector).next())
        .map(|node| node.text().collect::<String>().trim().to_string())
        .unwrap_or_default()
}

fn meta(doc: &Html, key: &str, value: &str) -> String {
    let selector = Selector::parse("meta").unwrap();
    for node in doc.select(&selector) {
        if node.value().attr(key) == Some(value) {
            return node.value().attr("content").unwrap_or_default().to_string();
        }
    }
    String::new()
}

fn dates(doc: &Html) -> Vec<String> {
    let selector = Selector::parse("time[datetime]").unwrap();
    let mut found: Vec<String> = doc
        .select(&selector)
        .filter_map(|node| node.value().attr("datetime").map(str::to_string))
        .collect();
    found.sort();
    found.dedup();
    found
}

fn phones(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for token in text.split(|c: char| !c.is_ascii_digit() && c != '+') {
        let digits: String = token.chars().filter(|c| c.is_ascii_digit()).collect();
        if digits.len() == 11 && (digits.starts_with('7') || digits.starts_with('8')) {
            let value = match digits.strip_prefix('8') {
                Some(rest) => format!("7{}", rest),
                None => digits,
            };
            if !found.contains(&value) {
                found.push(value);
            }
        }
    }
    found.truncate(5);
    found
}

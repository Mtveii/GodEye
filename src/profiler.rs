use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};

use chrono::NaiveDate;
use regex::Regex;
use scraper::{Html, Selector};

use reqwest::Client;

use crate::{
    collectors::base,
    config::Config,
    correlator::canonical,
    models::{
        Candidate as ModelCandidate, Finding, Profile, ProfileAttribute, ProfileCluster,
        ProfileLink, Seed,
    },
};

const SOCIAL_DOMAINS: &[(&str, &str)] = &[
    ("github.com", "GitHub"),
    ("t.me", "Telegram"),
    ("telegram.me", "Telegram"),
    ("vk.com", "ВКонтакте"),
    ("instagram.com", "Instagram"),
    ("twitter.com", "Twitter/X"),
    ("x.com", "Twitter/X"),
    ("facebook.com", "Facebook"),
    ("linkedin.com", "LinkedIn"),
    ("youtube.com", "YouTube"),
    ("ok.ru", "Одноклассники"),
    ("tiktok.com", "TikTok"),
    ("twitch.tv", "Twitch"),
    ("habr.com", "Habr"),
    ("dzen.ru", "Dzen"),
];

const SERVICE_DOMAINS: &[&str] = &[
    "google.",
    "yandex.",
    "schema.org",
    "w3.org",
    "wikipedia.org",
    "mail.ru",
    "ya.ru",
    "apple.com",
    "microsoft.com",
];

const CITIES: &[&str] = &[
    "Москва",
    "Санкт-Петербург",
    "Новосибирск",
    "Екатеринбург",
    "Казань",
    "Нижний Новгород",
    "Челябинск",
    "Самара",
    "Омск",
    "Ростов-на-Дону",
    "Уфа",
    "Пермь",
    "Краснодар",
    "Воронеж",
    "Сочи",
    "Калининград",
    "Владивосток",
    "Тюмень",
    "Тольятти",
    "Ижевск",
    "Барнаул",
    "Ульяновск",
    "Иркутск",
    "Хабаровск",
    "Ярославль",
    "Киев",
    "Минск",
    "Алматы",
    "Ташкент",
    "Лондон",
    "Берлин",
    "Нью-Йорк",
    "Париж",
    "Тбилиси",
    "Ереван",
];

const NAME_STOPWORDS: &[&str] = &[
    "telegram",
    "instagram",
    "youtube",
    "facebook",
    "linkedin",
    "github",
    "profile",
    "профиль",
    "канал",
    "channel",
    "vkontakte",
    "вконтакте",
    "подписчик",
    "subscribers",
    "reddit",
    "steam",
    "tiktok",
    "twitter",
    "vimeo",
    "flickr",
    "boosty",
    "mastodon",
    "docker",
    "habr",
    "soundcloud",
    "twitch",
    "community",
    "the",
    "programming",
    "competitions",
    "search",
    "results",
    "log",
    "hackerrank",
    "pubmed",
    "google",
    "yandex",
    "wikipedia",
    "последние",
    "latest",
    "посты",
    "posts",
];

#[derive(Clone)]
struct Candidate {
    value: String,
    weight: f64,
    sources: HashSet<String>,
    seed_hit: bool,
}

fn seed_values(seeds: &[Seed]) -> HashSet<String> {
    let mut set = HashSet::new();
    for seed in seeds {
        set.insert(seed.normalized.to_lowercase());
        set.insert(seed.value.to_lowercase());
        set.insert(seed.value.trim_start_matches('@').to_lowercase());
        let digits: String = seed.value.chars().filter(|c| c.is_ascii_digit()).collect();
        if digits.len() >= 10 {
            set.insert(digits);
        }
    }
    set
}

fn seed_match(value: &str, seeds: &HashSet<String>) -> bool {
    let lower = value.to_lowercase();
    if seeds.contains(&lower) || seeds.contains(lower.trim_start_matches('@')) {
        return true;
    }
    let digits: String = value.chars().filter(|c| c.is_ascii_digit()).collect();
    digits.len() >= 10 && seeds.contains(&digits)
}

struct PageInfo {
    title: String,
    text: String,
    description: String,
    links: Vec<String>,
}

fn domain_of(url: &str) -> String {
    let host = url
        .split("://")
        .nth(1)
        .unwrap_or(url)
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    host.trim_start_matches("www.").to_lowercase()
}

fn social_label(url: &str) -> Option<&'static str> {
    let domain = domain_of(url);
    SOCIAL_DOMAINS
        .iter()
        .find(|(suffix, _)| domain == *suffix || domain.ends_with(&format!(".{}", suffix)))
        .map(|(_, label)| *label)
}

fn page_parts(html: &str) -> PageInfo {
    let document = Html::parse_document(html);
    let title = Selector::parse("title")
        .ok()
        .and_then(|selector| document.select(&selector).next())
        .map(|node| node.text().collect::<String>())
        .unwrap_or_default();
    let mut parts: Vec<String> = Vec::new();
    let mut description = String::new();
    if let Ok(selector) = Selector::parse("meta") {
        for node in document.select(&selector) {
            let name = node.value().attr("name").unwrap_or_default();
            let property = node.value().attr("property").unwrap_or_default();
            if let Some(content) = node.value().attr("content") {
                parts.push(content.to_string());
                if (name == "description" || property == "og:description")
                    && description.is_empty()
                    && content.len() > description.len()
                {
                    description = content.to_string();
                }
            }
        }
    }
    if let Ok(selector) = Selector::parse("body") {
        if let Some(node) = document.select(&selector).next() {
            parts.push(node.text().collect::<Vec<_>>().join(" "));
        }
    }
    let mut links: Vec<String> = Vec::new();
    if let Ok(selector) = Selector::parse("a[href]") {
        for node in document.select(&selector) {
            if let Some(href) = node.value().attr("href") {
                if href.starts_with("http") && !links.contains(&href.to_string()) {
                    links.push(href.to_string());
                }
            }
        }
    }
    PageInfo {
        title,
        text: parts.join(" ").chars().take(20000).collect(),
        description,
        links,
    }
}

fn phone_value(raw: &str) -> Option<String> {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() != 11 || !(digits.starts_with('7') || digits.starts_with('8')) {
        return None;
    }
    let normalized = match digits.strip_prefix('8') {
        Some(rest) => format!("7{}", rest),
        None => digits,
    };
    Some(format!("+{}", normalized))
}

fn slice_around(text: &str, start: usize, end: usize, pad: usize) -> &str {
    let mut left = start.saturating_sub(pad);
    while left > 0 && !text.is_char_boundary(left) {
        left -= 1;
    }
    let mut right = (end + pad).min(text.len());
    while right < text.len() && !text.is_char_boundary(right) {
        right += 1;
    }
    &text[left..right]
}

fn phone_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?:\+?7|8)[\s\-()]*\d[\d\s\-()]{8,15}").unwrap())
}

fn email_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[\w.+-]+@[\w-]+\.[\w.-]+").unwrap())
}

fn birthday_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\b(?:\d{1,2}\.){2}(?:19|20)\d{2}\b|\b(?:19|20)\d{2}-\d{2}-\d{2}\b").unwrap()
    })
}

fn name_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?:Имя|Name|ФИО|Full name)\s*[:—-]\s*([A-Za-zА-Яа-яЁё\- ]{3,60})").unwrap()
    })
}

fn org_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)(?:организаци\w*|компани\w*|место работы|работает в|company|organisation|organization|employer)\s*[:—-]?\s*@?([A-Za-zА-Яа-яЁё0-9][A-Za-zА-Яа-яЁё0-9 .&\-]{1,40})",
        )
        .unwrap()
    })
}

fn website_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)(?:https?://(?:www\.)?|www\.)([a-z0-9][a-z0-9\-]*(?:\.[a-z0-9\-]+)+)")
            .unwrap()
    })
}

fn extract_phones(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for capture in phone_re().find_iter(text) {
        let raw = capture.as_str();
        let context = slice_around(text, capture.start(), capture.end(), 40).to_lowercase();
        let looks_like_phone = raw.starts_with('+')
            || context.contains("тел")
            || context.contains("phone")
            || context.contains("mobile");
        if !looks_like_phone {
            continue;
        }
        if let Some(value) = phone_value(raw) {
            if !out.contains(&value) {
                out.push(value);
            }
        }
    }
    out.truncate(5);
    out
}

const SERVICE_EMAIL_LOCALS: &[&str] = &[
    "support",
    "customerservice",
    "customer-service",
    "customersupport",
    "info",
    "sales",
    "help",
    "helpdesk",
    "contact",
    "noreply",
    "no-reply",
    "service",
    "abuse",
    "privacy",
    "security",
    "webmaster",
    "postmaster",
    "billing",
    "orders",
    "team",
    "admin",
    "office",
];

fn is_service_email(value: &str) -> bool {
    let local = value.split('@').next().unwrap_or_default();
    SERVICE_EMAIL_LOCALS.contains(&local)
}

fn extract_emails(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for capture in email_re().find_iter(text) {
        let value = capture.as_str().to_lowercase();
        if is_service_email(&value) {
            continue;
        }
        if !out.contains(&value) {
            out.push(value);
        }
    }
    out.truncate(5);
    out
}

fn valid_birthday(raw: &str) -> bool {
    let parsed = if let Some((d, rest)) = raw.split_once('.') {
        let mut it = rest.split('.');
        match (
            d.parse::<u32>(),
            it.next().and_then(|m| m.parse::<u32>().ok()),
            it.next().and_then(|y| y.parse::<i32>().ok()),
        ) {
            (Ok(day), Some(month), Some(year)) => NaiveDate::from_ymd_opt(year, month, day),
            _ => None,
        }
    } else {
        let mut it = raw.split('-');
        match (
            it.next().and_then(|y| y.parse::<i32>().ok()),
            it.next().and_then(|m| m.parse::<u32>().ok()),
            it.next().and_then(|d| d.parse::<u32>().ok()),
        ) {
            (Some(year), Some(month), Some(day)) => NaiveDate::from_ymd_opt(year, month, day),
            _ => None,
        }
    };
    parsed
        .map(|d| (1930..=2015).contains(&chrono::Datelike::year(&d)))
        .unwrap_or(false)
}

fn extract_birthdays(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for capture in birthday_re().find_iter(text) {
        let raw = capture.as_str();
        if !valid_birthday(raw) {
            continue;
        }
        let context = slice_around(text, capture.start(), capture.end(), 50).to_lowercase();
        let has_hint = ["рожден", "birth", "born", "bday", "д.р.", "др ", "возраст"]
            .iter()
            .any(|kw| context.contains(kw));
        if !has_hint {
            continue;
        }
        if !out.contains(&raw.to_string()) {
            out.push(raw.to_string());
        }
    }
    out.truncate(5);
    out
}

const TITLE_EXTRA_STOPWORDS: &[&str] = &[
    "overview",
    "developer",
    "engineer",
    "official",
    "account",
    "page",
    "user",
    "projects",
    "repositories",
    "blog",
    "home",
    "welcome",
    "sign",
    "login",
    "страница",
    "блог",
    "новости",
    "главная",
    "официальный",
];

fn extract_names(title: &str, text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for capture in name_re().captures_iter(text) {
        let value = capture[1]
            .split_whitespace()
            .take(4)
            .collect::<Vec<_>>()
            .join(" ");
        if value.len() >= 3 && !out.contains(&value) {
            out.push(value);
        }
    }
    let mut head = title;
    for separator in ["(", " / ", " | ", " – ", " — "] {
        head = head.split(separator).next().unwrap_or(head);
    }
    let words: Vec<&str> = head
        .split_whitespace()
        .filter(|word| {
            let lower = word.to_lowercase();
            word.chars()
                .next()
                .map(|c| c.is_uppercase())
                .unwrap_or(false)
                && word.chars().all(|c| c.is_alphanumeric() || c == '-')
                && word.len() > 1
                && !word.contains('=')
                && !NAME_STOPWORDS.iter().any(|stop| lower.contains(stop))
                && !TITLE_EXTRA_STOPWORDS.iter().any(|stop| lower == *stop)
        })
        .collect();
    if (2..=3).contains(&words.len()) {
        let candidate = words.join(" ");
        if !out.contains(&candidate) {
            out.push(candidate);
        }
    }
    out.truncate(5);
    out
}

fn extract_cities(text: &str) -> Vec<String> {
    let tokens: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric() && c != '-')
        .collect();
    let mut out = Vec::new();
    for city in CITIES {
        if tokens.iter().any(|token| token.eq_ignore_ascii_case(city))
            && !out.contains(&city.to_string())
        {
            out.push(city.to_string());
        }
    }
    out
}

fn extract_organizations(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for capture in org_re().captures_iter(text) {
        let value = capture[1]
            .trim()
            .trim_end_matches(['.', ',', ';'])
            .to_string();
        let lower = value.to_lowercase();
        let words = value.split_whitespace().count();
        if value.len() < 2
            || value.len() > 32
            || words > 4
            || NAME_STOPWORDS.iter().any(|stop| lower.contains(stop))
            || [
                "about",
                "resources",
                "blog",
                "customers",
                "partner",
                "name",
                "компания",
                "авторы",
                "песочница",
                "бизнес",
                "информация",
                "документы",
                "соглашение",
                "конфиденциальность",
                "данное",
                "изменение",
                "повлияет",
            ]
            .iter()
            .any(|stop| lower.contains(stop))
            || out.contains(&value)
        {
            continue;
        }
        out.push(value);
    }
    out.truncate(5);
    out
}

fn extract_websites(text: &str, _links: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut consider = |candidate: &str| {
        let domain = candidate.to_lowercase();
        let first_label = domain.split('.').next().unwrap_or_default();
        if domain.ends_with(".jpg")
            || domain.ends_with(".png")
            || domain.ends_with(".jpeg")
            || domain.ends_with(".gif")
            || domain.ends_with(".svg")
            || domain.ends_with(".css")
            || domain.ends_with(".js")
            || domain.ends_with(".onion")
            || domain.ends_with("githubusercontent.com")
            || domain.ends_with("googleusercontent.com")
            || domain.ends_with("twimg.com")
            || domain == "t.co"
            || ["com", "org", "net", "io", "app"].contains(&first_label)
            || SERVICE_DOMAINS.iter().any(|bad| domain.contains(bad))
            || SOCIAL_DOMAINS
                .iter()
                .any(|(suffix, _)| domain == *suffix || domain.ends_with(&format!(".{}", suffix)))
            || out.contains(&domain)
        {
            return;
        }
        out.push(domain);
    };
    for capture in website_re().captures_iter(text) {
        consider(&capture[1]);
    }
    out.truncate(5);
    out
}

fn extract_about(description: &str) -> Vec<String> {
    let value: String = description.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = value.to_lowercase();
    const BOILERPLATE: &[&str] = &[
        "followers",
        "following",
        "joined",
        "sign up",
        "log in",
        "see the latest",
        "discover",
        "stream tracks",
        "watch",
        "join ",
        "posts,",
        "create an account",
        "subscribe",
    ];
    if value.len() < 30
        || value.len() > 400
        || value.contains("width=")
        || BOILERPLATE.iter().any(|phrase| lower.contains(phrase))
    {
        return Vec::new();
    }
    vec![value.chars().take(220).collect()]
}

const SERVICE_PATHS: &[&str] = &[
    "privacy",
    "tos",
    "help",
    "about",
    "security",
    "platform",
    "resources",
    "articles",
    "policies",
    "login",
    "signup",
    "explore",
    "home",
    "settings",
];

fn same_platform(label: &str, platform: &str) -> bool {
    let label = label.to_lowercase();
    let platform = platform.to_lowercase();
    label == platform
        || label
            .split('/')
            .map(|part| part.trim())
            .any(|part| part == platform)
}

fn extract_external_links(links: &[String], source_platform: &str) -> Vec<String> {
    let mut out = Vec::new();
    for link in links {
        let Some(label) = social_label(link) else {
            continue;
        };
        if same_platform(label, source_platform) {
            continue;
        }
        let host_and_path = link.split("://").nth(1).unwrap_or(link);
        let path = host_and_path
            .split_once('/')
            .map(|(_, rest)| rest)
            .unwrap_or_default()
            .to_lowercase();
        let segments: Vec<&str> = path.split('/').collect();
        if segments
            .iter()
            .any(|segment| SERVICE_PATHS.contains(segment))
        {
            continue;
        }
        let value = link.trim_end_matches('/').to_string();
        if !out.contains(&value) {
            out.push(value);
        }
    }
    out.truncate(8);
    out
}

fn into_attributes(map: HashMap<String, Candidate>) -> Vec<ProfileAttribute> {
    let mut attributes: Vec<ProfileAttribute> = map
        .into_values()
        .map(|candidate| {
            let mut platforms: Vec<String> = candidate.sources.iter().cloned().collect();
            platforms.sort();
            ProfileAttribute {
                value: candidate.value,
                confidence: (candidate.weight
                    + 0.2 * candidate.sources.len().saturating_sub(1) as f64
                    + if candidate.seed_hit { 0.15 } else { 0.0 })
                .min(0.99),
                sources: candidate.sources.len(),
                platforms,
            }
        })
        .collect();
    attributes.sort_by(|a, b| {
        b.confidence
            .partial_cmp(&a.confidence)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.sources.cmp(&a.sources))
    });
    attributes.truncate(8);
    attributes
}

fn platform_label(finding: &Finding) -> String {
    if finding.platform.is_empty() {
        finding.source_id.clone()
    } else {
        finding.platform.clone()
    }
}

fn key_label(key: &str) -> &'static str {
    match key {
        "phone" => "общий телефон",
        "email" => "общая почта",
        "tg" | "username" => "общий логин",
        "name" => "похожее имя",
        _ => "общий идентификатор",
    }
}

fn shared_via(first: &Finding, second: &Finding) -> Option<String> {
    for (key, values) in &first.identifiers {
        if let Some(other) = second.identifiers.get(key) {
            for value in values {
                let canon = canonical(key, value);
                if canon.is_empty() {
                    continue;
                }
                if other
                    .iter()
                    .any(|candidate| canonical(key, candidate) == canon)
                {
                    return Some(format!("{}: {}", key_label(key), value));
                }
            }
        }
    }
    None
}

fn cluster_links(accounts: &[Finding]) -> Vec<ProfileLink> {
    let mut links: Vec<ProfileLink> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut push = |link: ProfileLink, links: &mut Vec<ProfileLink>| {
        let id = format!("{}|{}|{}", link.from, link.to, link.url);
        if !seen.contains(&id) {
            seen.push(id);
            links.push(link);
        }
    };
    for j in 1..accounts.len() {
        for i in 0..j {
            if let Some(via) = shared_via(&accounts[i], &accounts[j]) {
                push(
                    ProfileLink {
                        from: platform_label(&accounts[i]),
                        to: platform_label(&accounts[j]),
                        via,
                        url: accounts[j].url.clone(),
                    },
                    &mut links,
                );
                break;
            }
        }
    }
    for account in accounts {
        let Some(html) = base::cached_body(&account.url) else {
            continue;
        };
        let page = page_parts(&html);
        for href in &page.links {
            if let Some(label) = social_label(href) {
                push(
                    ProfileLink {
                        from: platform_label(account),
                        to: label.to_string(),
                        via: "ссылка со страницы".to_string(),
                        url: href.clone(),
                    },
                    &mut links,
                );
            }
        }
    }
    links.truncate(30);
    links
}

fn aggregate(findings: &[Finding], seed_set: &HashSet<String>) -> Profile {
    let mut names: HashMap<String, Candidate> = HashMap::new();
    let mut phones: HashMap<String, Candidate> = HashMap::new();
    let mut cities: HashMap<String, Candidate> = HashMap::new();
    let mut emails: HashMap<String, Candidate> = HashMap::new();
    let mut birthdays: HashMap<String, Candidate> = HashMap::new();
    let mut usernames: HashMap<String, Candidate> = HashMap::new();
    let mut organizations: HashMap<String, Candidate> = HashMap::new();
    let mut websites: HashMap<String, Candidate> = HashMap::new();
    let mut abouts: HashMap<String, Candidate> = HashMap::new();
    let mut external_links: HashMap<String, Candidate> = HashMap::new();

    for finding in findings {
        let source = platform_label(finding);
        for (key, values) in &finding.identifiers {
            if key == "username" || key == "tg" {
                for value in values {
                    let hit = seed_match(value, seed_set);
                    let entry = usernames.entry(value.clone()).or_insert_with(|| Candidate {
                        value: value.clone(),
                        weight: 0.0,
                        sources: HashSet::new(),
                        seed_hit: hit,
                    });
                    entry.weight = entry.weight.max(finding.confidence);
                    entry.sources.insert(source.clone());
                }
            }
        }
        let html = match base::cached_body(&finding.url) {
            Some(html) => html,
            None => continue,
        };
        let page = page_parts(&html);
        let add = |map: &mut HashMap<String, Candidate>, values: Vec<String>| {
            for value in values {
                let hit = seed_match(&value, seed_set);
                let entry = map.entry(value.clone()).or_insert_with(|| Candidate {
                    value,
                    weight: 0.0,
                    sources: HashSet::new(),
                    seed_hit: hit,
                });
                entry.weight = entry.weight.max(finding.confidence);
                entry.sources.insert(source.clone());
            }
        };
        add(&mut phones, extract_phones(&page.text));
        add(&mut emails, extract_emails(&page.text));
        add(&mut birthdays, extract_birthdays(&page.text));
        add(&mut names, extract_names(&page.title, &page.text));
        add(&mut cities, extract_cities(&page.text));
        add(&mut organizations, extract_organizations(&page.text));
        add(&mut websites, extract_websites(&page.text, &page.links));
        add(&mut abouts, extract_about(&page.description));
        add(
            &mut external_links,
            extract_external_links(&page.links, &source),
        );
    }

    Profile {
        names: into_attributes(names),
        phones: into_attributes(phones),
        cities: into_attributes(cities),
        emails: into_attributes(emails),
        birthdays: into_attributes(birthdays),
        usernames: into_attributes(usernames),
        organizations: into_attributes(organizations),
        websites: into_attributes(websites),
        abouts: into_attributes(abouts),
        external_links: into_attributes(external_links),
        clusters: Vec::new(),
    }
}

pub async fn expand_chain(
    client: &Client,
    cfg: &Config,
    findings: &[Finding],
    seeds: &[Seed],
) -> Vec<Finding> {
    let mut known_urls: HashSet<String> = findings
        .iter()
        .map(|finding| finding.url.trim_end_matches('/').to_lowercase())
        .collect();
    let seed_names: Vec<String> = seeds
        .iter()
        .flat_map(|seed| {
            [
                seed.normalized.to_lowercase(),
                seed.value.trim_start_matches('@').to_lowercase(),
            ]
        })
        .filter(|value| !value.is_empty())
        .collect();
    let mut known_names: HashSet<String> = HashSet::new();
    for finding in findings {
        for (key, values) in &finding.identifiers {
            if key == "username" || key == "tg" {
                for value in values {
                    known_names.insert(value.trim_start_matches('@').to_lowercase());
                }
            }
        }
    }
    let mut out: Vec<Finding> = Vec::new();
    for finding in findings {
        if out.len() >= 16 {
            break;
        }
        let Some(html) = base::cached_body(&finding.url) else {
            continue;
        };
        let page = page_parts(&html);
        let source_label = platform_label(finding);
        let mut taken = 0;
        for link in &page.links {
            if taken >= 3 || out.len() >= 16 {
                break;
            }
            let Some(label) = social_label(link) else {
                continue;
            };
            if same_platform(label, &source_label) {
                continue;
            }
            let key = link.trim_end_matches('/').to_lowercase();
            if known_urls.contains(&key) {
                continue;
            }
            let host_and_path = link.split("://").nth(1).unwrap_or(link);
            let path = host_and_path
                .split_once('/')
                .map(|(_, rest)| rest)
                .unwrap_or_default()
                .to_lowercase();
            if path
                .split('/')
                .any(|segment| SERVICE_PATHS.contains(&segment))
            {
                continue;
            }
            let Some(response) =
                base::fetch_raw(client, cfg, link, cfg.request_timeout.min(4)).await
            else {
                continue;
            };
            if !response.ok || response.body.len() < 1000 {
                continue;
            }
            let body = String::from_utf8_lossy(&response.body).into_owned();
            let info = page_parts(&body);
            let username = link
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .trim_start_matches('@')
                .split(['?', '#'])
                .next()
                .unwrap_or_default()
                .to_string();
            let haystack = format!("{} {}", link.to_lowercase(), info.title.to_lowercase());
            let mut confidence = 0.55;
            if seed_names
                .iter()
                .any(|seed| !seed.is_empty() && haystack.contains(seed))
            {
                confidence = 0.8;
            } else if known_names
                .iter()
                .any(|name| !name.is_empty() && haystack.contains(name))
            {
                confidence = 0.7;
            }
            let snippet: String = info.title.chars().take(200).collect();
            let mut item = Finding::new("chain", label).with_url(link, &snippet);
            item.platform = label.to_string();
            item.confidence = confidence;
            if !username.is_empty() {
                item = item.with_identifier("username", &username);
            }
            known_urls.insert(key);
            out.push(item);
            taken += 1;
        }
    }
    out
}

pub fn build_profile(
    findings: &[Finding],
    candidates: &[ModelCandidate],
    seeds: &[Seed],
) -> Profile {
    let seed_set = seed_values(seeds);
    let mut profile = aggregate(findings, &seed_set);
    profile.clusters = candidates
        .iter()
        .filter(|candidate| candidate.accounts.len() > 1)
        .map(|candidate| ProfileCluster {
            id: candidate.id,
            confidence: candidate.confidence,
            accounts: candidate
                .accounts
                .iter()
                .map(|account| {
                    if account.url.is_empty() {
                        platform_label(account)
                    } else {
                        format!("{} — {}", platform_label(account), account.url)
                    }
                })
                .collect(),
            links: cluster_links(&candidate.accounts),
            profile: aggregate(&candidate.accounts, &seed_set),
        })
        .collect();
    profile
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Finding;

    #[test]
    fn extracts_organization_and_website() {
        let organizations = extract_organizations("Работает в: Яндекс, Москва");
        assert!(organizations
            .iter()
            .any(|value| value.starts_with("Яндекс")));
        let websites = extract_websites(
            "Сайт: https://example.dev обо мне",
            &["https://github.com/someone".to_string()],
        );
        assert_eq!(websites, vec!["example.dev".to_string()]);
    }

    #[test]
    fn rejects_boilerplate_about() {
        let junk =
            extract_about("0 followers · 15 following. Joined Apr 2016. See the latest posts");
        assert!(junk.is_empty());
        let real = extract_about("Founder and CEO of a large technology company since 2013");
        assert_eq!(real.len(), 1);
    }

    #[test]
    fn skips_service_emails() {
        let emails = extract_emails(
            "customerservice@underarmour.com, support@shop.example, ivan.petrov@mail.ru",
        );
        assert_eq!(emails, vec!["ivan.petrov@mail.ru".to_string()]);
    }

    #[test]
    fn seed_match_wins_scoring() {
        let mut first = Finding::new("a", "username");
        first.platform = "GitHub".to_string();
        first = first.with_identifier("username", "someone_else");
        let mut second = Finding::new("b", "username");
        second.platform = "Telegram".to_string();
        second = second.with_identifier("tg", "@durov");
        let seeds = vec![Seed {
            kind: "tg".to_string(),
            value: "@durov".to_string(),
            normalized: "durov".to_string(),
        }];
        let profile = build_profile(&[first, second], &[], &seeds);
        assert_eq!(
            profile.usernames.first().map(|a| a.value.as_str()),
            Some("@durov")
        );
    }

    #[test]
    fn extracts_social_links() {
        let links = extract_external_links(
            &[
                "https://t.me/someone".to_string(),
                "https://example.com/page".to_string(),
            ],
            "GitHub",
        );
        assert_eq!(links, vec!["https://t.me/someone".to_string()]);
    }

    #[test]
    fn cluster_links_follow_shared_phone() {
        let mut first = Finding::new("a", "username");
        first.platform = "GitHub".to_string();
        first = first.with_identifier("phone", "+79001234567");
        let mut second = Finding::new("b", "username");
        second.platform = "Telegram".to_string();
        second = second.with_identifier("phone", "89001234567");
        let links = cluster_links(&[first, second]);
        assert_eq!(links.len(), 1);
        assert!(links[0].via.contains("телефон"));
    }

    #[test]
    fn build_profile_keeps_cluster_chain() {
        let mut first = Finding::new("a", "username");
        first.platform = "GitHub".to_string();
        first = first.with_identifier("tg", "@durov");
        let mut second = Finding::new("b", "username");
        second.platform = "Telegram".to_string();
        second = second.with_identifier("tg", "durov");
        let candidate = ModelCandidate {
            id: 1,
            accounts: vec![first.clone(), second.clone()],
            identifiers: HashMap::new(),
            confidence: 0.9,
            conflicts: Vec::new(),
        };
        let profile = build_profile(&[first, second], &[candidate], &[]);
        assert_eq!(profile.clusters.len(), 1);
        assert_eq!(
            profile.clusters[0].links.len(),
            1,
            "общий логин должен связать кластер"
        );
    }

    #[test]
    fn extracts_phone_with_cyrillic_prefix_and_filters_birthdays() {
        let phones = extract_phones("Контактный телефон: 8 (999) 123-45-67 для связи");
        assert_eq!(phones, vec!["+79991234567".to_string()]);
        assert!(extract_birthdays("Опубликовано 15.03.2021 на сайте").is_empty());
        assert!(extract_birthdays("Дата рождения: 31.02.1995").is_empty());
        assert_eq!(
            extract_birthdays("Дата рождения: 10.05.1990"),
            vec!["10.05.1990".to_string()]
        );
    }
}

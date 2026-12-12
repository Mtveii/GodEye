use godeye::{
    correlator,
    models::{Finding, Seed},
    normalize, sources,
};

fn config() -> godeye::config::Config {
    godeye::config::Config::from_env()
}

#[test]
fn parses_mixed_seeds() {
    let seeds = normalize::parse_seeds(
        "Иван Иванов +7 999 123-45-67 ivan@example.com @ivan_spy t.me/ivan_spy example.org 1.2.3.4",
        None,
    );
    let kinds: Vec<&str> = seeds.iter().map(|s| s.kind.as_str()).collect();
    assert!(kinds.contains(&"email"));
    assert!(kinds.contains(&"phone"));
    assert!(kinds.contains(&"tg"));
    assert!(kinds.contains(&"name"));
    assert!(kinds.contains(&"domain"));
    assert!(kinds.contains(&"ip"));
    assert!(seeds.iter().any(|s| s.normalized == "+79991234567"));
    assert_eq!(seeds.iter().filter(|s| s.kind == "tg").count(), 1);
}

#[test]
fn normalizes_phone_and_username() {
    assert_eq!(
        normalize::normalize_phone("8 999 123-45-67"),
        "+79991234567"
    );
    assert_eq!(
        normalize::normalize_username("https://t.me/User_Name"),
        "user_name"
    );
    assert_eq!(
        normalize::md5_hex(b"test"),
        "098f6bcd4621d373cade4e832627b4f6"
    );
}

#[test]
fn correlates_findings_by_shared_identifier() {
    let mut first = Finding::new("vk", "social");
    first = first
        .with_identifier("email", "a@b.com")
        .with_identifier("phone", "+79990000000");
    first.confidence = 0.8;
    let mut second = Finding::new("tg", "telegram");
    second = second.with_identifier("email", "a@b.com");
    second.confidence = 0.7;
    let candidates = correlator::merge(vec![first, second]);
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].accounts.len(), 2);
    assert!(candidates[0].confidence > 0.8);
    assert!(candidates[0].identifiers["email"].contains(&"a@b.com".to_string()));
}

#[test]
fn keeps_unrelated_findings_separate() {
    let first = Finding::new("a", "social").with_identifier("email", "a@b.com");
    let second = Finding::new("b", "social").with_identifier("email", "c@d.com");
    assert_eq!(correlator::merge(vec![first, second]).len(), 2);
}

#[test]
fn loads_source_registry() {
    let sources = sources::load("src/sources.yaml").expect("registry must load");
    assert!(sources.len() > 150);
    assert!(sources.iter().any(|s| s.id == "google"));
    assert!(sources.iter().any(|s| s.id == "egrul"));
    assert!(sources.iter().any(|s| s.access == "tor"));
}

#[test]
fn marks_unavailable_sources() {
    let cfg = config();
    let sources = sources::load("src/sources.yaml").unwrap();
    assert!(
        !sources.iter().any(|s| s.access == "paid"),
        "в реестре не должно быть платных источников"
    );
    let login = sources.iter().find(|s| s.access == "login").unwrap();
    let tor = sources.iter().find(|s| s.access == "tor").unwrap();
    let free = sources.iter().find(|s| s.access == "free").unwrap();
    assert!(sources::skip_reason(login, &cfg).is_some());
    assert!(sources::skip_reason(tor, &cfg).is_some());
    assert!(sources::skip_reason(free, &cfg).is_none());
}

#[test]
fn seeds_match_source_inputs() {
    let seed = Seed {
        kind: "phone".to_string(),
        value: "+79990000000".to_string(),
        normalized: "+79990000000".to_string(),
    };
    let sources = sources::load("src/sources.yaml").unwrap();
    let phone_sources: Vec<_> = sources
        .iter()
        .filter(|s| sources::matches(s, std::slice::from_ref(&seed.kind)))
        .collect();
    assert!(phone_sources.len() > 10);
}

#[test]
fn canonicalizes_identifiers() {
    use godeye::correlator::canonical;
    assert_eq!(
        canonical("phone", "+7 999 123-45-67"),
        canonical("phone", "89991234567")
    );
    assert_eq!(canonical("email", "Ivan@Example.COM"), "ivan@example.com");
    assert_eq!(
        canonical("tg", "@Ivan_Spy"),
        canonical("tg", "t.me/ivan_spy")
    );
    assert_eq!(
        canonical("name", "Иванов Иван"),
        canonical("name", "иван иванов")
    );
    assert_eq!(canonical("domain", "www.Example.com"), "example.com");
}

#[test]
fn matches_fuzzy_names() {
    use godeye::correlator::similarity;
    assert!(similarity("иван иванов", "иванов иван") >= 0.75);
    assert!(similarity("ivan ivanov", "ivan ivanoff") >= 0.75);
    assert!(similarity("иван иванов", "пётр петров") < 0.75);
}

#[test]
fn links_variant_identifiers_and_email_local_part() {
    use godeye::correlator::{canonical, merge};

    let mut phone_one = Finding::new("vk", "social").with_identifier("phone", "+7 999 123-45-67");
    phone_one.confidence = 0.7;
    let mut phone_two =
        Finding::new("telegram", "telegram").with_identifier("phone", "89991234567");
    phone_two.confidence = 0.8;
    let mut email = Finding::new("github", "code").with_identifier("email", "IVAN@example.com");
    email.confidence = 0.6;
    let mut username = Finding::new("site_x", "username").with_identifier("username", "@ivan");
    username.confidence = 0.9;
    let mut name_one = Finding::new("records", "records_ru").with_identifier("name", "Иванов Иван");
    name_one.confidence = 0.5;
    let mut name_two = Finding::new("news", "news").with_identifier("name", "иван иванович");
    name_two.confidence = 0.5;

    let candidates = merge(vec![
        phone_one, phone_two, email, username, name_one, name_two,
    ]);
    assert_eq!(candidates.len(), 3);
    assert!(candidates
        .iter()
        .any(|c| c.accounts.len() == 2 && c.identifiers.contains_key("phone")));
    assert!(candidates.iter().any(|c| {
        c.accounts.len() == 2
            && c.identifiers.contains_key("email")
            && c.identifiers.contains_key("username")
    }));
    assert!(candidates
        .iter()
        .any(|c| c.accounts.len() == 2 && c.identifiers.contains_key("name")));
    assert_eq!(canonical("phone", "+7 999 123-45-67"), "79991234567");
}

#[test]
fn perceptual_hash_matches_same_and_rejects_other_image() {
    use image::{DynamicImage, ImageOutputFormat, RgbaImage};

    fn png(width: u32, height: u32, seed: u8) -> Vec<u8> {
        let mut image = RgbaImage::new(width, height);
        for y in 0..height {
            for x in 0..width {
                image.put_pixel(
                    x,
                    y,
                    image::Rgba([seed.wrapping_mul(x as u8 + y as u8 + 1), 0, 0, 255]),
                );
            }
        }
        let mut bytes = Vec::new();
        DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                ImageOutputFormat::Png,
            )
            .unwrap();
        bytes
    }

    let first = png(32, 32, 7);
    let same = png(32, 32, 7);
    let other = png(32, 32, 200);
    assert!(godeye::face::is_match(&first, &same, 4));
    assert!(!godeye::face::is_match(&first, &other, 4));
}

#[test]
fn redacts_bot_token_from_logs() {
    let token = "123456:ABCDEF-secret";
    let message = format!(
        "GET https://api.telegram.org/bot{}/getUpdates failed",
        token
    );
    let safe = godeye::config::redact(&message, token);
    assert!(!safe.contains(token));
    assert!(safe.contains("[REDACTED]"));
}

#[test]
fn validates_configuration_bounds() {
    let mut cfg = config();
    assert!(cfg.validate().is_ok());
    cfg.max_concurrent = 0;
    assert!(cfg.validate().is_err());
    cfg.max_concurrent = 8;
    cfg.sources_path = "does-not-exist.yaml".to_string();
    assert!(cfg.validate().is_err());
    cfg.sources_path = "src/sources.yaml".to_string();
    cfg.tor_enabled = true;
    assert!(cfg.validate().is_err());
}

#[test]
fn report_shows_only_found_data() {
    let mut report = godeye::models::Report::new(
        vec![Seed {
            kind: "tg".to_string(),
            value: "test_user".to_string(),
            normalized: "test_user".to_string(),
        }],
        2,
    );
    report
        .sources_skipped
        .insert("pimEyes".to_string(), "нужен платный ключ".to_string());
    report.findings.push(
        Finding::new("tme_public_preview", "telegram")
            .with_url("https://t.me/s/test_user", "Telegram: @test_user"),
    );
    let markdown = godeye::report::markdown(&report);
    assert!(markdown.contains("Telegram: @test_user"));
    assert!(!markdown.contains("нужен платный ключ"));
    assert!(!markdown.contains("не проверено"));
    assert!(!markdown.contains("Sources not checked"));
}

#[test]
fn telegram_report_escapes_html_in_plain_sources() {
    let mut report = godeye::models::Report::new(
        vec![Seed {
            kind: "tg".to_string(),
            value: "test_user".to_string(),
            normalized: "test_user".to_string(),
        }],
        3,
    );
    report
        .findings
        .push(Finding::new("tme_public_preview", "telegram").with_url(
            "https://t.me/s/test_user?a=1&b=2",
            "Telegram <test_user> & друзья",
        ));
    let html = godeye::report::telegram_html(&report);
    assert!(html.contains("<a href=\"https://t.me/s/test_user?a=1&amp;b=2\">"));
    assert!(html.contains("&lt;test_user&gt;"));
    assert!(html.contains("уровень 3"));
    assert!(html.contains("Источники"));
}

#[test]
fn detects_not_found_pages() {
    assert!(godeye::verifier::is_not_found_page(
        "<html><head><title>404 Not Found</title></head><body>error</body></html>"
    ));
    assert!(godeye::verifier::is_not_found_page(
        "<html><head><title></title></head><body><h1>Страница не найдена</h1></body></html>"
    ));
    assert!(!godeye::verifier::is_not_found_page(
        &("<html><head><title>Pavel Durov – Telegram</title></head><body><p>Posts about 404 errors and not found pages in web search</p><p>".to_string() + &"a".repeat(600) + "</p></body></html>")
    ));
}

#[test]
fn search_levels_change_confidence_threshold() {
    assert_eq!(godeye::engine::min_confidence(1), 0.85);
    assert_eq!(godeye::engine::min_confidence(2), 0.5);
    assert_eq!(godeye::engine::min_confidence(3), 0.1);
    let mut cfg = config();
    cfg.search_level = 4;
    assert!(cfg.validate().is_err());
}

#[test]
fn keeps_only_best_link_per_resource() {
    let mut first = Finding::new("youtube_a", "social").with_url("https://youtube.com/@one", "one");
    first.platform = "YouTube".to_string();
    first.confidence = 0.9;
    let mut second =
        Finding::new("youtube_b", "social").with_url("https://youtube.com/@two", "two");
    second.platform = "YouTube".to_string();
    second.confidence = 0.5;
    let mut other = Finding::new("vk", "social").with_url("https://vk.com/id1", "vk");
    other.platform = "VK".to_string();
    other.confidence = 0.8;
    let out = godeye::engine::dedupe_by_resource(vec![first, second, other]);
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].url, "https://youtube.com/@one");
    assert!(out.iter().all(|finding| finding.confidence >= 0.8));
}

#[test]
fn level_one_profile_rejects_unconfirmed_attributes() {
    use godeye::models::ProfileAttribute;

    let mut report = godeye::models::Report::new(Vec::new(), 1);
    report.profile.cities.push(ProfileAttribute {
        value: "Москва".to_string(),
        confidence: 0.6,
        sources: 1,
        platforms: vec!["Поиск".to_string()],
    });
    let card = godeye::report::profile_message(&report);
    assert!(card.is_none());
    assert!(godeye::report::telegram_html(&report).contains("Недостаточно подтвержденных данных"));
}

#[test]
fn level_one_report_is_a_single_compact_block() {
    let mut report = godeye::models::Report::new(
        vec![Seed {
            kind: "tg".to_string(),
            value: "test_user".to_string(),
            normalized: "test_user".to_string(),
        }],
        1,
    );
    let mut first = Finding::new("tme_public_preview", "telegram")
        .with_url("https://t.me/s/test_user", "Telegram: @test_user");
    first.confidence = 0.9;
    report.findings.push(first);
    let mut description = Finding::new("site_youtube", "username")
        .with_url("https://youtube.com/@test_user", "YouTube: channel");
    description.confidence = 0.9;
    description.platform = "YouTube".to_string();
    report.findings.push(description);
    let html = godeye::report::telegram_html(&report);
    assert!(html.contains("уровень 1"));
    assert!(html.contains("<a href=\"https://t.me/s/test_user\">"));
    assert!(html.contains("<a href=\"https://youtube.com/@test_user\">"));
    assert!(html.contains("Источники"));
    assert!(html.len() < 4000);
}

#[test]
fn parses_uppercase_email_and_rejects_invalid_ip() {
    let seeds = normalize::parse_seeds("Ivan@Example.COM 999.999.999.999", None);
    assert!(seeds
        .iter()
        .any(|s| s.kind == "email" && s.normalized == "ivan@example.com"));
    assert!(!seeds.iter().any(|s| s.kind == "domain"));
    assert!(!seeds.iter().any(|s| s.kind == "ip"));
}

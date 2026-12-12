use godeye::models::{ProfileAttribute, ProfileCluster, ProfileLink, Report, Seed};

#[test]
fn report_contains_probable_profile() {
    let mut report = Report::new(
        vec![Seed {
            kind: "tg".to_string(),
            value: "test_user".to_string(),
            normalized: "test_user".to_string(),
        }],
        2,
    );
    report.profile.names.push(ProfileAttribute {
        value: "Иван Иванов".to_string(),
        confidence: 0.9,
        sources: 3,
        platforms: vec!["GitHub".to_string()],
    });
    report.profile.cities.push(ProfileAttribute {
        value: "Москва".to_string(),
        confidence: 0.8,
        sources: 2,
        platforms: vec!["Telegram".to_string()],
    });
    report.profile.usernames.push(ProfileAttribute {
        value: "test_user".to_string(),
        confidence: 0.9,
        sources: 5,
        platforms: vec!["GitHub".to_string()],
    });
    report.profile.websites.push(ProfileAttribute {
        value: "junk.example".to_string(),
        confidence: 0.5,
        sources: 1,
        platforms: vec!["GitHub".to_string()],
    });
    report.profile.birthdays.push(ProfileAttribute {
        value: "10.05.1990".to_string(),
        confidence: 0.7,
        sources: 2,
        platforms: vec!["VK".to_string()],
    });
    report.profile.clusters.push(ProfileCluster {
        id: 1,
        confidence: 0.9,
        accounts: vec![
            "GitHub — https://github.com/test_user".to_string(),
            "Telegram — https://t.me/test_user".to_string(),
        ],
        links: vec![ProfileLink {
            from: "GitHub".to_string(),
            to: "Telegram".to_string(),
            via: "общий логин: test_user".to_string(),
            url: "https://t.me/test_user".to_string(),
        }],
        profile: Default::default(),
    });
    let card = godeye::report::profile_message(&report).expect("карточка профиля");
    assert!(card.contains("Общий профиль"));
    assert!(card.contains("<b>ФИО:</b> Иван Иванов"));
    assert!(card.contains("<b>Возраст:</b>"));
    assert!(card.contains("<b>Дата рождения:</b> 10.05.1990"));
    assert!(card.contains("<b>Город:</b> Москва"));
    assert!(!card.contains("ист."));
    assert!(!card.contains("GitHub"));
    assert!(!card.contains("Логины"));
    assert!(!card.contains("Сайты"));
    assert!(!card.contains("junk.example"));
    let html = godeye::report::telegram_html(&report);
    assert!(!html.contains("Общий профиль"));
    assert!(html.contains("Цепочки сходства"));
    assert!(html.contains("общий логин"));
    let markdown = godeye::report::markdown(&report);
    assert!(markdown.contains("## Общий профиль"));
    assert!(markdown.contains("- Возраст:"));
    assert!(markdown.contains("## Цепочки сходства"));
    assert!(markdown.contains("## Источники (ссылки)"));
    let profile_pos = markdown.find("## Общий профиль").unwrap();
    let sources_pos = markdown.find("## Источники (ссылки)").unwrap();
    assert!(profile_pos < sources_pos);
}

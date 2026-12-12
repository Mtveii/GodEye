use godeye::models::{ProfileAttribute, Report, Seed};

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
    });
    report.profile.cities.push(ProfileAttribute {
        value: "Москва".to_string(),
        confidence: 0.8,
        sources: 2,
    });
    let html = godeye::report::telegram_html(&report);
    assert!(html.contains("Вероятный профиль"));
    assert!(html.contains("Иван Иванов"));
    assert!(html.contains("Москва"));
    assert!(html.contains("проверено"));
}

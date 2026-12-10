use reqwest::Client;

use crate::{
    config::Config,
    models::{Finding, Seed},
    sources::SourceSpec,
};

use super::base;

const RU_PREFIXES: &[(&str, &str)] = &[
    ("900", "Москва/ЦФО"),
    ("901", "Москва/ЦФО"),
    ("902", "ЦФО"),
    ("903", "Москва"),
    ("905", "Москва"),
    ("906", "ЦФО"),
    ("908", "ЦФО"),
    ("909", "Москва"),
    ("910", "Санкт-Петербург/СЗФО"),
    ("911", "СЗФО"),
    ("912", "СЗФО"),
    ("913", "Сибирь"),
    ("916", "Москва/МО"),
    ("917", "Москва/МО"),
    ("918", "Поволжье"),
    ("919", "Москва/МО"),
    ("920", "Поволжье"),
    ("921", "СЗФО"),
    ("922", "Урал"),
    ("923", "Сибирь"),
    ("925", "Москва/МО"),
    ("926", "ЦФО"),
    ("927", "ЮФО"),
    ("928", "ЮФО"),
    ("929", "Москва"),
    ("930", "ДФО"),
    ("931", "ДФО"),
    ("932", "Сибирь"),
    ("933", "Сибирь"),
    ("950", "Москва"),
    ("951", "Санкт-Петербург"),
    ("952", "СЗФО"),
    ("953", "Сибирь"),
    ("960", "Урал"),
    ("961", "ЮФО"),
    ("962", "Сибирь"),
    ("963", "ЮФО"),
    ("964", "Поволжье"),
    ("965", "Москва"),
    ("966", "ЦФО"),
    ("967", "Москва/МО"),
    ("968", "Москва/МО"),
    ("969", "Москва"),
    ("977", "Москва"),
    ("978", "Санкт-Петербург"),
    ("999", "Москва"),
];

pub async fn run(
    client: &Client,
    cfg: &Config,
    _sources: &[SourceSpec],
    seeds: &[Seed],
) -> Vec<Finding> {
    let mut out = Vec::new();
    for seed in seeds.iter().filter(|s| s.kind == "phone") {
        let digits: String = seed
            .normalized
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        if digits.starts_with('7') && digits.len() >= 10 {
            let prefix = &digits[1..4];
            if let Some((_, region)) = RU_PREFIXES.iter().find(|(p, _)| *p == prefix) {
                let mut finding = Finding::new("phone_prefix", "phone")
                    .with_identifier("phone", &seed.normalized);
                finding.platform = "phone region".to_string();
                finding.snippet = format!("Регион выдачи номера: {}", region);
                finding.confidence = 0.6;
                out.push(finding);
            }
        }
        let sites: &[(&str, &str)] = &[
            ("SpravkaRU", "spravkaru.net"),
            ("WhoCallsMe", "whocallme.com"),
            ("NumberingPlan", "numberingplan.com"),
            ("PhoneInfoga", "phoneinfoga.com"),
            ("VK", "vk.com"),
            ("Instagram", "instagram.com"),
        ];
        out.extend(base::dork_sites(client, cfg, std::slice::from_ref(seed), sites, "phone").await);
    }
    out
}

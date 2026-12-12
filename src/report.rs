use chrono::{Datelike, Utc};

use crate::models::{Profile, Report};

pub fn markdown(report: &Report) -> String {
    let mut out = String::new();
    out.push_str("# GodEye — найденное\n\n");
    out.push_str(&format!("Время: {}\n", report.generated_at));
    out.push_str("Сиды: ");
    out.push_str(
        &report
            .seeds
            .iter()
            .map(|seed| format!("{} `{}`", seed.kind, seed.value))
            .collect::<Vec<_>>()
            .join(", "),
    );
    out.push_str(&format!(
        "\n\nУровень поиска: {} | Находок: {}\n\n",
        report.level,
        report.findings.len()
    ));

    out.push_str(&profile_markdown(report));
    out.push_str(&clusters_markdown(report));
    out.push_str("\n## Источники (ссылки)\n");
    if report.findings.is_empty() {
        out.push_str("Не удалось найти ничего по открытым источникам.\n");
    }
    for finding in &report.findings {
        out.push_str(&format!(
            "\n- **{}** [{}] (уверенность {:.2})\n",
            if finding.platform.is_empty() {
                finding.source_id.clone()
            } else {
                finding.platform.clone()
            },
            finding.category,
            finding.confidence
        ));
        if !finding.snippet.is_empty() {
            out.push_str(&format!("  {}\n", finding.snippet.replace('\n', " ")));
        }
        if !finding.url.is_empty() {
            out.push_str(&format!("  {}\n", finding.url));
        }
    }

    out
}

pub fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn html_link(url: &str, label: &str) -> String {
    if url.starts_with("http://") || url.starts_with("https://") {
        format!(
            "<a href=\"{}\">{}</a>",
            escape_html(url),
            escape_html(label)
        )
    } else {
        escape_html(label)
    }
}

fn parse_birthday(value: &str) -> Option<(i32, u32, u32)> {
    let dotted: Vec<&str> = value.split('.').collect();
    if dotted.len() == 3 {
        return Some((
            dotted[2].parse().ok()?,
            dotted[1].parse().ok()?,
            dotted[0].parse().ok()?,
        ));
    }
    let dashed: Vec<&str> = value.split('-').collect();
    if dashed.len() == 3 {
        return Some((
            dashed[0].parse().ok()?,
            dashed[1].parse().ok()?,
            dashed[2].parse().ok()?,
        ));
    }
    None
}

fn age_years(profile: &Profile, level: u8) -> Option<u32> {
    let today = Utc::now().date_naive();
    let minimum = match level {
        1 => 0.85,
        2 => 0.5,
        _ => 0.1,
    };
    for attribute in &profile.birthdays {
        if attribute.sources < 2 {
            continue;
        }
        if attribute.confidence < minimum {
            continue;
        }
        let Some((year, month, day)) = parse_birthday(&attribute.value) else {
            continue;
        };
        if !(1900..=2100).contains(&year) || !(1..=12).contains(&month) || day == 0 || day > 31 {
            continue;
        }
        let mut age = today.year() - year;
        if (today.month(), today.day()) < (month, day) {
            age -= 1;
        }
        if age >= 0 {
            return Some(age as u32);
        }
    }
    None
}

fn age_word(age: u32) -> &'static str {
    let last_two = age % 100;
    let last = age % 10;
    if (11..=14).contains(&last_two) {
        "лет"
    } else if last == 1 {
        "год"
    } else if (2..=4).contains(&last) {
        "года"
    } else {
        "лет"
    }
}

fn confidence_word(confidence: f64) -> &'static str {
    if confidence >= 0.8 {
        "проверено"
    } else if confidence >= 0.5 {
        "вероятно"
    } else {
        "неточно"
    }
}

fn display_platform(finding: &crate::models::Finding) -> &str {
    match finding.platform.as_str() {
        "" => &finding.source_id,
        "phone region" => "Регион номера",
        "phone hint" => "Упоминание номера",
        "registration hint" => "Упоминание регистрации",
        "reverse image" => "Поиск по фото",
        "face match" => "Совпадение фото",
        "Telegram activity" => "Активность Telegram",
        "search" => "Поиск",
        other => other,
    }
}

fn profile_categories(
    profile: &Profile,
) -> Vec<(&'static str, &Vec<crate::models::ProfileAttribute>)> {
    vec![
        ("Имена", &profile.names),
        ("Телефоны", &profile.phones),
        ("Города", &profile.cities),
        ("Почты", &profile.emails),
        ("Даты рождения", &profile.birthdays),
        ("Логины", &profile.usernames),
        ("Организации", &profile.organizations),
        ("Сайты", &profile.websites),
        ("О себе", &profile.abouts),
        ("Внешние ссылки", &profile.external_links),
    ]
}

fn attribute_text(attribute: &crate::models::ProfileAttribute) -> String {
    let platforms = if attribute.platforms.is_empty() {
        String::new()
    } else {
        format!("; {}", attribute.platforms.join(", "))
    };
    format!(
        "{} ({}; источников: {}{})",
        attribute.value,
        confidence_word(attribute.confidence),
        attribute.sources,
        platforms,
    )
}

fn profile_markdown(report: &Report) -> String {
    let mut out = String::new();
    out.push_str("## Общий профиль\n");
    let mut any = false;
    for (label, values) in profile_categories(&report.profile) {
        if values.is_empty() {
            continue;
        }
        any = true;
        let rendered: Vec<String> = values.iter().map(attribute_text).collect();
        out.push_str(&format!("- {}: {}\n", label, rendered.join("; ")));
    }
    if let Some(age) = age_years(&report.profile, report.level) {
        any = true;
        out.push_str(&format!("- Возраст: {} {}\n", age, age_word(age)));
    }
    if !any {
        out.push_str("Не выделено.\n");
    }
    out
}

fn clusters_markdown(report: &Report) -> String {
    if report.profile.clusters.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    out.push_str("\n## Цепочки сходства\n");
    for cluster in &report.profile.clusters {
        out.push_str(&format!(
            "\n### Кластер {} — уверенность {:.2}\n",
            cluster.id, cluster.confidence
        ));
        for link in &cluster.links {
            out.push_str(&format!(
                "- {} —({})→ {} {}\n",
                link.from, link.via, link.to, link.url
            ));
        }
        let mut facts: Vec<String> = Vec::new();
        for values in [
            &cluster.profile.names,
            &cluster.profile.phones,
            &cluster.profile.cities,
            &cluster.profile.emails,
        ] {
            if let Some(first) = values.first() {
                facts.push(first.value.clone());
            }
        }
        if !facts.is_empty() {
            out.push_str(&format!("- Инфо кластера: {}\n", facts.join("; ")));
        }
        if let Some(candidate) = report
            .candidates
            .iter()
            .find(|candidate| candidate.id == cluster.id)
        {
            for conflict in &candidate.conflicts {
                out.push_str(&format!("- несоответствие: {}\n", conflict));
            }
        }
        for account in &cluster.accounts {
            out.push_str(&format!("- {}\n", account));
        }
    }
    out
}

pub fn profile_message(report: &Report) -> Option<String> {
    let profile = &report.profile;
    let mut lines: Vec<String> = Vec::new();
    let minimum = match report.level {
        1 => 0.85,
        2 => 0.5,
        _ => 0.1,
    };
    let mut field = |label: &str, values: &[crate::models::ProfileAttribute], limit: usize| {
        let rendered: Vec<String> = values
            .iter()
            .filter(|attribute| {
                attribute.confidence >= minimum && (report.level != 1 || attribute.sources >= 2)
            })
            .take(limit)
            .map(|attribute| escape_html(&attribute.value))
            .collect();
        if !rendered.is_empty() {
            lines.push(format!("<b>{}:</b> {}", label, rendered.join(", ")));
        }
    };
    let strong_names: Vec<crate::models::ProfileAttribute> = profile
        .names
        .iter()
        .filter(|attribute| {
            attribute.confidence >= minimum && (report.level != 1 || attribute.sources >= 2)
        })
        .cloned()
        .collect();
    field("ФИО", &strong_names, 3);
    field("Телефон", &profile.phones, 2);
    field("Почта", &profile.emails, 2);
    field("Дата рождения", &profile.birthdays, 1);
    field("Город", &profile.cities, 2);
    field("Организация", &profile.organizations, 2);
    field("О себе", &profile.abouts, 1);
    if let Some(age) = age_years(profile, report.level) {
        let position = if strong_names.is_empty() { 0 } else { 1 };
        lines.insert(
            position,
            format!("<b>Возраст:</b> {} {}", age, age_word(age)),
        );
    }
    if lines.is_empty() {
        return None;
    }
    let mut out = String::from("<b>Общий профиль</b>\n");
    out.push_str(&lines.join("\n"));
    Some(out)
}

fn format_cluster_account(raw: &str) -> String {
    if let Some((label, url)) = raw.split_once(" — ") {
        html_link(url.trim(), label.trim())
    } else {
        escape_html(raw)
    }
}

fn clusters_html(profile: &Profile) -> String {
    if profile.clusters.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    out.push_str("<b>Цепочки сходства</b>\n");
    for cluster in &profile.clusters {
        out.push_str(&format!(
            "\n<b>Кластер {}</b> · {} · {} акк.\n",
            cluster.id,
            confidence_word(cluster.confidence),
            cluster.accounts.len()
        ));
        for link in &cluster.links {
            out.push_str(&format!(
                "{} → {} ({})\n",
                escape_html(&link.from),
                escape_html(&link.to),
                escape_html(&link.via)
            ));
        }
        if !cluster.accounts.is_empty() {
            let accounts: Vec<String> = cluster
                .accounts
                .iter()
                .map(|account| format_cluster_account(account))
                .collect();
            out.push_str(&format!("Аккаунты: {}\n", accounts.join(", ")));
        }
    }
    out.push('\n');
    out
}

fn level_one_html(report: &Report) -> String {
    let mut out = String::new();
    out.push_str("<b>GodEye — уровень 1</b>\n");
    out.push_str("<i>только проверенное, одним сообщением</i>\n\n");
    let header = match profile_message(report) {
        Some(card) => card,
        None => "<b>Общий профиль</b>\nНедостаточно подтвержденных данных.".to_string(),
    };
    out.push_str(&header);
    out.push('\n');
    out.push_str(&format!(
        "<b>Запрос:</b> {}\n\n",
        escape_html(
            &report
                .seeds
                .iter()
                .map(|seed| format!("{} {}", seed.kind, seed.value))
                .collect::<Vec<_>>()
                .join(", ")
        )
    ));
    if report.findings.is_empty() {
        out.push_str("Достоверной информации не найдено.\n");
        return out;
    }
    out.push_str("<b>Источники</b>\n");
    for (index, finding) in report.findings.iter().enumerate() {
        let label = display_platform(finding);
        let snippet: String = finding.snippet.chars().take(90).collect();
        let title = format!("{}. {}", index + 1, label);
        let title = html_link(&finding.url, &title);
        let mut line = format!(
            "<b>{}</b> · <i>{}</i>\n",
            title,
            confidence_word(finding.confidence)
        );
        if !snippet.is_empty() {
            line.push_str(&format!("   {}\n", escape_html(&snippet)));
        }
        line.push('\n');
        if out.chars().count() + line.chars().count() > 3800 {
            break;
        }
        out.push_str(&line);
    }
    out
}

pub fn telegram_html(report: &Report) -> String {
    if report.level == 1 {
        return level_one_html(report);
    }
    let mut out = String::new();
    out.push_str(&format!("<b>GodEye — уровень {}</b>\n", report.level));
    out.push_str(&format!("<i>найдено: {}</i>\n\n", report.findings.len()));
    out.push_str(&format!(
        "<b>Запрос:</b> {}\n\n",
        escape_html(
            &report
                .seeds
                .iter()
                .map(|seed| format!("{} {}", seed.kind, seed.value))
                .collect::<Vec<_>>()
                .join(", ")
        )
    ));
    out.push_str(&clusters_html(&report.profile));
    out.push_str("<b>Источники</b>\n");
    if report.findings.is_empty() {
        out.push_str("По открытым источникам ничего не найдено.\n");
    }
    for (index, finding) in report.findings.iter().enumerate() {
        let label = display_platform(finding);
        let title = format!("{}. {}", index + 1, label);
        let snippet: String = finding.snippet.chars().take(120).collect();
        let title = html_link(&finding.url, &title);
        out.push_str(&format!(
            "<b>{}</b> · <i>{}</i> · {}\n",
            title,
            escape_html(&finding.category),
            confidence_word(finding.confidence)
        ));
        if !snippet.is_empty() {
            out.push_str(&format!("   {}\n", escape_html(&snippet)));
        }
        out.push('\n');
    }
    out
}

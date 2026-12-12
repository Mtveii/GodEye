use crate::models::{Profile, Report};

pub fn markdown(report: &Report) -> String {
    let mut out = String::new();
    out.push_str("# GodEye — найденное\n\n");
    out.push_str(&format!("Запрос: {}\n", report.generated_at));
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

    out.push_str("## Вероятный профиль\n");
    let mut profile_rows: Vec<(String, String)> = Vec::new();
    for (label, values) in [
        ("Имя", &report.profile.names),
        ("Телефон", &report.profile.phones),
        ("Город", &report.profile.cities),
        ("Почта", &report.profile.emails),
        ("Дата рождения", &report.profile.birthdays),
        ("Логин", &report.profile.usernames),
    ] {
        if let Some(first) = values.first() {
            profile_rows.push((
                label.to_string(),
                format!(
                    "{} ({:.2}, источников: {})",
                    first.value, first.confidence, first.sources
                ),
            ));
        }
    }
    if profile_rows.is_empty() {
        out.push_str("Не выделено.\n");
    }
    for (label, value) in profile_rows {
        out.push_str(&format!("- {}: {}\n", label, value));
    }
    out.push_str("\n## Все находки\n");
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

    if !report.candidates.is_empty() {
        out.push_str("\n## Связанные профили\n");
        for candidate in &report.candidates {
            out.push_str(&format!(
                "\n### Профиль {} — уверенность {:.2}\n",
                candidate.id, candidate.confidence
            ));
            for conflict in &candidate.conflicts {
                out.push_str(&format!("- несоответствие: {}\n", conflict));
            }
            for account in &candidate.accounts {
                out.push_str(&format!("- {} {}\n", account.platform, account.url));
            }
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

fn confidence_word(confidence: f64) -> &'static str {
    if confidence >= 0.8 {
        "проверено"
    } else if confidence >= 0.5 {
        "вероятно"
    } else {
        "неточно"
    }
}

fn profile_html(profile: &Profile) -> String {
    let mut out = String::new();
    out.push_str("<b>Вероятный профиль</b>\n");
    let mut any = false;
    let mut line = |label: &str, values: &[crate::models::ProfileAttribute]| {
        if let Some(first) = values.first() {
            out.push_str(&format!(
                "{}: <b>{}</b> · <i>{}, {} ист.</i>\n",
                label,
                escape_html(&first.value),
                confidence_word(first.confidence),
                first.sources
            ));
            any = true;
        }
    };
    line("Имя", &profile.names);
    line("Телефон", &profile.phones);
    line("Город", &profile.cities);
    line("Почта", &profile.emails);
    line("Дата рождения", &profile.birthdays);
    line("Логин", &profile.usernames);
    if !any {
        out.push_str("Не удалось выделить имя, телефон или город.\n");
    }
    out.push('\n');
    out
}

fn level_one_html(report: &Report) -> String {
    let mut out = String::new();
    out.push_str("<b>GodEye — уровень 1</b>\n");
    out.push_str("<i>только проверенное, одним сообщением</i>\n\n");
    out.push_str(&profile_html(&report.profile));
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
    out.push_str("<b>Найденное</b>\n");
    for (index, finding) in report.findings.iter().enumerate() {
        let label = if finding.platform.is_empty() {
            &finding.source_id
        } else {
            &finding.platform
        };
        let snippet: String = finding.snippet.chars().take(90).collect();
        let title = format!("{}. {}", index + 1, label);
        let line = if finding.url.is_empty() {
            format!("{}\n   {}\n\n", escape_html(&title), escape_html(&snippet))
        } else {
            format!(
                "<a href=\"{}\">{}</a> · <i>{}</i>\n   {}\n\n",
                escape_html(&finding.url),
                escape_html(&title),
                confidence_word(finding.confidence),
                escape_html(&snippet)
            )
        };
        if out.len() + line.len() > 3800 {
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
    out.push_str(&profile_html(&report.profile));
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
    out.push_str("<b>Найденное</b>\n");
    if report.findings.is_empty() {
        out.push_str("По открытым источникам ничего не найдено.\n");
    }
    for (index, finding) in report.findings.iter().enumerate() {
        let label = if finding.platform.is_empty() {
            &finding.source_id
        } else {
            &finding.platform
        };
        let title = format!("{}. {}", index + 1, label);
        let snippet: String = finding.snippet.chars().take(120).collect();
        let head = if finding.url.is_empty() {
            escape_html(&title)
        } else {
            format!(
                "<a href=\"{}\">{}</a>",
                escape_html(&finding.url),
                escape_html(&title)
            )
        };
        out.push_str(&format!(
            "{} · <i>{}</i> · {}\n",
            head,
            escape_html(&finding.category),
            confidence_word(finding.confidence)
        ));
        if !snippet.is_empty() {
            out.push_str(&format!("   {}\n", escape_html(&snippet)));
        }
        out.push('\n');
    }
    if !report.candidates.is_empty() {
        out.push_str("<b>Связанные профили</b>\n");
        for candidate in &report.candidates {
            out.push_str(&format!(
                "\n<b>Профиль {}</b> — {}\n",
                candidate.id,
                confidence_word(candidate.confidence)
            ));
            for conflict in &candidate.conflicts {
                out.push_str(&format!("несоответствие: {}\n", escape_html(conflict)));
            }
            for account in &candidate.accounts {
                let label = if account.platform.is_empty() {
                    &account.source_id
                } else {
                    &account.platform
                };
                if account.url.is_empty() {
                    out.push_str(&format!("• {}\n", escape_html(label)));
                } else {
                    out.push_str(&format!(
                        "• <a href=\"{}\">{}</a>\n",
                        escape_html(&account.url),
                        escape_html(label)
                    ));
                }
            }
        }
    }
    out
}

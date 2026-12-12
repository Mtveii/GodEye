use std::io::{Read, Write};

use plotters::prelude::*;

use crate::models::{Candidate, Report};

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

    out.push_str("## Все находки\n");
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

fn level_one_html(report: &Report) -> String {
    let mut out = String::new();
    out.push_str("<b>GodEye</b> | уровень 1 | проверенная информация\n");
    out.push_str(&format!(
        "Сиды: {}\n\n",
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
    for finding in &report.findings {
        let label = if finding.platform.is_empty() {
            &finding.source_id
        } else {
            &finding.platform
        };
        let snippet: String = finding.snippet.chars().take(90).collect();
        let line = if finding.url.is_empty() {
            format!(
                "- <b>{}</b>: {}\n",
                escape_html(label),
                escape_html(&snippet)
            )
        } else {
            format!(
                "- <a href=\"{}\"><b>{}</b></a>: {}\n",
                escape_html(&finding.url),
                escape_html(label),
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
    out.push_str(&format!(
        "<b>GodEye</b> | уровень {} | находок: {}\n",
        report.level,
        report.findings.len()
    ));
    out.push_str(&format!(
        "Сиды: {}\n\n",
        escape_html(
            &report
                .seeds
                .iter()
                .map(|seed| format!("{} {}", seed.kind, seed.value))
                .collect::<Vec<_>>()
                .join(", ")
        )
    ));
    out.push_str("<b>Найденное:</b>\n");
    if report.findings.is_empty() {
        out.push_str("По открытым источникам ничего не найдено.\n");
    }
    for finding in &report.findings {
        let label = if finding.platform.is_empty() {
            &finding.source_id
        } else {
            &finding.platform
        };
        let mut text = label.clone();
        if !finding.snippet.is_empty() {
            let snippet: String = finding.snippet.chars().take(140).collect();
            text.push_str(": ");
            text.push_str(&snippet);
        }
        let safe = escape_html(&text);
        if finding.url.is_empty() {
            out.push_str(&format!("- {} ({:.2})\n", safe, finding.confidence));
        } else {
            out.push_str(&format!(
                "- <a href=\"{}\">{}</a> ({:.2})\n",
                escape_html(&finding.url),
                safe,
                finding.confidence
            ));
        }
    }
    if !report.candidates.is_empty() {
        out.push_str("\n<b>Связанные профили:</b>\n");
        for candidate in &report.candidates {
            out.push_str(&format!(
                "\n<b>Профиль {}</b> — уверенность {:.2}\n",
                candidate.id, candidate.confidence
            ));
            for account in &candidate.accounts {
                let label = if account.platform.is_empty() {
                    &account.source_id
                } else {
                    &account.platform
                };
                if account.url.is_empty() {
                    out.push_str(&format!("- {}\n", escape_html(label)));
                } else {
                    out.push_str(&format!(
                        "- <a href=\"{}\">{}</a>\n",
                        escape_html(&account.url),
                        escape_html(label)
                    ));
                }
            }
        }
    }
    out
}

pub fn graph_png(report: &Report, candidates: &[Candidate]) -> anyhow::Result<Vec<u8>> {
    let path = "/tmp/godeye_graph.png";
    let area = BitMapBackend::new(path, (1100, 760)).into_drawing_area();
    area.fill(&WHITE)?;
    area.draw(&Text::new(
        format!("GodEye graph — {} candidates", candidates.len()),
        (30, 25),
        ("sans-serif", 22).into_font(),
    ))?;
    let nodes = report.seeds.len() + candidates.len();
    let radius = 260.0;
    let cx = 550.0;
    let cy = 420.0;
    let mut points: Vec<(i32, i32)> = Vec::new();
    for i in 0..nodes {
        let angle = std::f64::consts::TAU * i as f64 / nodes.max(1) as f64;
        points.push((
            (cx + radius * angle.cos()) as i32,
            (cy + radius * angle.sin()) as i32,
        ));
    }
    for (i, seed) in report.seeds.iter().enumerate() {
        for (j, candidate) in candidates.iter().enumerate() {
            let hit = candidate
                .identifiers
                .values()
                .flatten()
                .any(|v| v == &seed.normalized);
            if hit {
                let from = points[i];
                let to = points[report.seeds.len() + j];
                area.draw(&PathElement::new(vec![from, to], BLUE))?;
            }
        }
    }
    for (i, seed) in report.seeds.iter().enumerate() {
        let p = points[i];
        area.draw(&Circle::new(p, 11, ShapeStyle::from(&RED).filled()))?;
        area.draw(&Text::new(
            seed.kind.clone(),
            (p.0 + 14, p.1 - 8),
            ("sans-serif", 13).into_font(),
        ))?;
    }
    for (j, candidate) in candidates.iter().enumerate() {
        let p = points[report.seeds.len() + j];
        area.draw(&Circle::new(p, 11, ShapeStyle::from(&GREEN).filled()))?;
        area.draw(&Text::new(
            format!("#{} {:.2}", candidate.id, candidate.confidence),
            (p.0 + 14, p.1 - 8),
            ("sans-serif", 13).into_font(),
        ))?;
    }
    area.present()?;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?.read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub fn write_report_files(report: &Report) -> anyhow::Result<(String, Vec<u8>)> {
    let json = report.to_json();
    let mut file = std::fs::File::create("/tmp/godeye_report.json")?;
    file.write_all(json.as_bytes())?;
    Ok((json, graph_png(report, &report.candidates)?))
}

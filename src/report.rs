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
    out.push_str(&format!("\n\nНаходок: {}\n\n", report.findings.len()));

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

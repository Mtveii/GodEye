use std::io::{Read, Write};

use plotters::prelude::*;

use crate::models::{Candidate, Report};

pub fn markdown(report: &Report) -> String {
    let mut out = String::new();
    out.push_str("# GodEye report\n\n");
    out.push_str(&format!("Generated: {}\n", report.generated_at));
    out.push_str(&format!(
        "Coverage: {}%\n\n",
        (report.coverage() * 100.0).round() / 100.0
    ));
    out.push_str("## Seeds\n");
    for seed in &report.seeds {
        out.push_str(&format!("- {} `{}`\n", seed.kind, seed.value));
    }
    out.push_str("\n## Candidates\n");
    if report.candidates.is_empty() {
        out.push_str("No correlated candidates found.\n");
    }
    for candidate in &report.candidates {
        out.push_str(&format!(
            "\n### Candidate {} — confidence {:.2}\n",
            candidate.id, candidate.confidence
        ));
        for conflict in &candidate.conflicts {
            out.push_str(&format!("- conflict: {}\n", conflict));
        }
        for account in &candidate.accounts {
            out.push_str(&format!(
                "- [{}] {} {} ({})\n",
                account.source_id, account.platform, account.url, account.category
            ));
            if !account.snippet.is_empty() {
                out.push_str(&format!("  {}\n", account.snippet));
            }
        }
    }
    out.push_str("\n## Sources not checked\n");
    for (id, reason) in &report.sources_skipped {
        out.push_str(&format!("- {}: {}\n", id, reason));
    }
    if !report.warnings.is_empty() {
        out.push_str("\n## Warnings\n");
        for warning in &report.warnings {
            out.push_str(&format!("- {}\n", warning));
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

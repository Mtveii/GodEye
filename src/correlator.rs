use std::collections::{HashMap, HashSet};

use crate::models::{Candidate, Finding};

pub fn canonical(key: &str, value: &str) -> String {
    let value = value.trim().to_lowercase();
    match key {
        "phone" => {
            let digits: String = value.chars().filter(|c| c.is_ascii_digit()).collect();
            if digits.len() == 11 && digits.starts_with('8') {
                format!("7{}", &digits[1..])
            } else {
                digits
            }
        }
        "tg" | "username" => value
            .trim_start_matches('@')
            .trim_start_matches("https://t.me/")
            .trim_start_matches("http://t.me/")
            .trim_start_matches("t.me/")
            .trim_end_matches('/')
            .to_string(),
        "name" => {
            let mut parts: Vec<&str> = value
                .split(|c: char| !c.is_alphanumeric())
                .filter(|part| !part.is_empty())
                .collect();
            parts.sort_unstable();
            parts.join(" ")
        }
        "domain" => value.trim_start_matches("www.").to_string(),
        "url" => value
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .trim_start_matches("www.")
            .trim_end_matches('/')
            .to_string(),
        _ => value,
    }
}

fn levenshtein(a: &[u8], b: &[u8]) -> usize {
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0usize; b.len() + 1];
    for (i, left) in a.iter().enumerate() {
        current[0] = i + 1;
        for (j, right) in b.iter().enumerate() {
            let cost = usize::from(left != right);
            current[j + 1] = (current[j] + 1)
                .min(previous[j + 1] + 1)
                .min(previous[j] + cost);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

pub fn similarity(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.0;
    }
    let left: HashSet<&str> = a.split_whitespace().collect();
    let right: HashSet<&str> = b.split_whitespace().collect();
    let intersection = left.intersection(&right).count() as f64;
    let union = left.union(&right).count().max(1) as f64;
    let jaccard = intersection / union;
    let mut best_token: f64 = 0.0;
    for first in &left {
        for second in &right {
            let distance = levenshtein(first.as_bytes(), second.as_bytes());
            let longest = first.len().max(second.len()).max(1) as f64;
            best_token = best_token.max(1.0 - distance as f64 / longest);
        }
    }
    if left.len() == 1 && right.len() == 1 {
        return jaccard.max(best_token);
    }
    if intersection >= 1.0 {
        return jaccard.max(best_token * 0.9);
    }
    jaccard
}

fn find(parent: &mut [usize], mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

fn union(parent: &mut [usize], a: usize, b: usize) {
    let ra = find(parent, a);
    let rb = find(parent, b);
    if ra != rb {
        parent[rb] = ra;
    }
}

pub fn merge(findings: Vec<Finding>) -> Vec<Candidate> {
    let n = findings.len();
    if n == 0 {
        return Vec::new();
    }
    let mut parent: Vec<usize> = (0..n).collect();
    let mut exact: HashMap<String, usize> = HashMap::new();
    let mut urls: HashMap<String, usize> = HashMap::new();
    let mut names: Vec<(usize, String)> = Vec::new();
    let mut emails: Vec<(usize, String)> = Vec::new();
    let mut usernames: Vec<(usize, String)> = Vec::new();

    for (i, finding) in findings.iter().enumerate() {
        for (key, values) in &finding.identifiers {
            for value in values {
                let normalized = canonical(key, value);
                let id = format!("{}:{}", key, normalized);
                if let Some(&other) = exact.get(&id) {
                    union(&mut parent, i, other);
                } else {
                    exact.insert(id, i);
                }
                match key.as_str() {
                    "name" => names.push((i, normalized)),
                    "email" => emails.push((i, normalized)),
                    "tg" | "username" => usernames.push((i, normalized)),
                    _ => {}
                }
            }
        }
        if !finding.url.is_empty() {
            let id = canonical("url", &finding.url);
            if let Some(&other) = urls.get(&id) {
                union(&mut parent, i, other);
            } else {
                urls.insert(id, i);
            }
        }
    }

    for (i, email) in &emails {
        let local = email.split('@').next().unwrap_or(email);
        for (j, username) in &usernames {
            if local == username || similarity(local, username) >= 0.85 {
                union(&mut parent, *i, *j);
            }
        }
    }

    let pairs = names.len().saturating_mul(names.len()).min(4000);
    for a in 0..names.len().min(64) {
        for b in (a + 1)..names.len().min(64) {
            if similarity(&names[a].1, &names[b].1) >= 0.75 {
                union(&mut parent, names[a].0, names[b].0);
            }
            if a * names.len() + b >= pairs {
                break;
            }
        }
    }

    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..n {
        groups.entry(find(&mut parent, i)).or_default().push(i);
    }
    let mut candidates: Vec<Candidate> = groups
        .into_values()
        .enumerate()
        .map(|(id, members)| {
            let accounts: Vec<Finding> = members.iter().map(|&i| findings[i].clone()).collect();
            let sources: HashSet<&str> = accounts.iter().map(|a| a.source_id.as_str()).collect();
            let categories: HashSet<&str> = accounts.iter().map(|a| a.category.as_str()).collect();
            let sum: f64 = accounts.iter().map(|a| a.confidence).sum();
            let base = sum / accounts.len() as f64;
            let boost = 0.1 * sources.len().saturating_sub(1) as f64
                + if categories.len() >= 3 { 0.05 } else { 0.0 };
            let confidence = (base + boost).min(0.99);
            let mut identifiers: HashMap<String, Vec<String>> = HashMap::new();
            for account in &accounts {
                for (key, values) in &account.identifiers {
                    let entry = identifiers.entry(key.clone()).or_default();
                    for value in values {
                        if !entry.contains(value) {
                            entry.push(value.clone());
                        }
                    }
                }
            }
            let mut conflicts = Vec::new();
            for (key, values) in &identifiers {
                let distinct: HashSet<String> =
                    values.iter().map(|value| canonical(key, value)).collect();
                if distinct.len() > 1 {
                    let mut list: Vec<String> = distinct.into_iter().collect();
                    list.sort();
                    conflicts.push(format!("{}: {}", key, list.join(" | ")));
                }
            }
            Candidate {
                id: id + 1,
                accounts,
                identifiers,
                confidence,
                conflicts,
            }
        })
        .collect();
    candidates.sort_by(|a, b| {
        b.confidence
            .partial_cmp(&a.confidence)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    candidates
}

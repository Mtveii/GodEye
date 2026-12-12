use std::collections::HashMap;

use chrono::Utc;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Seed {
    pub kind: String,
    pub value: String,
    pub normalized: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Finding {
    pub source_id: String,
    pub category: String,
    pub platform: String,
    pub url: String,
    pub query: String,
    pub identifiers: HashMap<String, Vec<String>>,
    pub snippet: String,
    pub confidence: f64,
    pub collected_at: String,
    pub note: String,
}

impl Finding {
    pub fn new(source_id: &str, category: &str) -> Self {
        Self {
            source_id: source_id.to_string(),
            category: category.to_string(),
            platform: String::new(),
            url: String::new(),
            query: String::new(),
            identifiers: HashMap::new(),
            snippet: String::new(),
            confidence: 0.5,
            collected_at: Utc::now().to_rfc3339(),
            note: String::new(),
        }
    }

    pub fn with_identifier(mut self, key: &str, value: &str) -> Self {
        self.identifiers
            .entry(key.to_string())
            .or_default()
            .push(value.to_string());
        self
    }

    pub fn with_url(mut self, url: &str, snippet: &str) -> Self {
        self.url = url.to_string();
        self.snippet = snippet.chars().take(300).collect();
        self
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Candidate {
    pub id: usize,
    pub accounts: Vec<Finding>,
    pub identifiers: HashMap<String, Vec<String>>,
    pub confidence: f64,
    pub conflicts: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ProfileAttribute {
    pub value: String,
    pub confidence: f64,
    pub sources: usize,
    #[serde(default)]
    pub platforms: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ProfileLink {
    pub from: String,
    pub to: String,
    pub via: String,
    pub url: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ProfileCluster {
    pub id: usize,
    pub confidence: f64,
    pub accounts: Vec<String>,
    pub links: Vec<ProfileLink>,
    pub profile: Profile,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Profile {
    pub names: Vec<ProfileAttribute>,
    pub phones: Vec<ProfileAttribute>,
    pub cities: Vec<ProfileAttribute>,
    pub emails: Vec<ProfileAttribute>,
    pub birthdays: Vec<ProfileAttribute>,
    pub usernames: Vec<ProfileAttribute>,
    pub organizations: Vec<ProfileAttribute>,
    pub websites: Vec<ProfileAttribute>,
    pub abouts: Vec<ProfileAttribute>,
    pub external_links: Vec<ProfileAttribute>,
    #[serde(default)]
    pub clusters: Vec<ProfileCluster>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report {
    pub seeds: Vec<Seed>,
    pub findings: Vec<Finding>,
    pub candidates: Vec<Candidate>,
    pub sources_checked: Vec<String>,
    pub sources_skipped: HashMap<String, String>,
    pub level: u8,
    pub profile: Profile,
    pub generated_at: String,
    pub warnings: Vec<String>,
}

impl Report {
    pub fn new(seeds: Vec<Seed>, level: u8) -> Self {
        Self {
            seeds,
            findings: Vec::new(),
            candidates: Vec::new(),
            sources_checked: Vec::new(),
            sources_skipped: HashMap::new(),
            level,
            profile: Profile::default(),
            generated_at: Utc::now().to_rfc3339(),
            warnings: Vec::new(),
        }
    }

    pub fn coverage(&self) -> f64 {
        let total = self.sources_checked.len() + self.sources_skipped.len();
        if total == 0 {
            return 0.0;
        }
        (self.sources_checked.len() as f64 / total as f64 * 100.0).round() / 100.0
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}

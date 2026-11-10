//! The releases on GitHub, read with gh's login (the repo is private): the list, and which of them an update may take.
//! A release is an update only once its app archive (`*.zip`) and the archive's `.sha256` are attached. A release
//! GitHub marks as a pre-release is a beta, which an update takes only with Beta updates on.
use std::time::Duration;

use prw_core::gh::{Failed, Gh};
use serde_json::Value;

use crate::version;

pub struct Release {
    pub version: String,
    pub date: String,
    pub notes: String,
    pub url: String,
    pub archive: String,
    pub sha: String,
    pub beta: bool,
}

/// What gh said, as one line.
pub fn said(failed: Failed) -> String {
    match failed {
        Failed::TimedOut => "gh took too long".into(),
        Failed::Said(line) => line,
    }
}

#[allow(clippy::disallowed_methods)] // stray until github-owner
fn api(host: &str, path: &str) -> Result<Value, String> {
    let gh = Gh::find()?;
    let reply = gh
        .call(host, &["api".into(), path.into()], Duration::from_secs(60))
        .map_err(said)?;
    serde_json::from_str(&reply.out).map_err(|why| format!("the release list is not JSON: {why}"))
}

fn full(entry: &Value) -> bool {
    entry["draft"] != true && entry["prerelease"] != true && entry["tag_name"].is_string()
}

/// The address of the release list.
pub fn list_path(repo: &str) -> String {
    format!("repos/{repo}/releases?per_page=30")
}

/// The newest 30 releases of `repo` (drafts and pre-releases too). When they hold no full release (betas piled up),
/// GitHub's Latest goes after them: the newest full release, which an update with Beta updates off takes.
pub fn list(host: &str, repo: &str) -> Result<Vec<Value>, String> {
    let mut entries = api(host, &list_path(repo))?
        .as_array()
        .cloned()
        .unwrap_or_default();
    if !entries.is_empty() && !entries.iter().any(full) {
        if let Ok(latest) = api(host, &format!("repos/{repo}/releases/latest")) {
            if full(&latest) {
                entries.push(latest);
            }
        }
    }
    Ok(entries)
}

/// The releases (`vX.Y.Z`, no draft) with their archive and its `.sha256`, newest first.
pub fn updates(entries: &[Value]) -> Vec<Release> {
    let mut found: Vec<Release> = entries
        .iter()
        .filter(|entry| entry["draft"] != true)
        .filter_map(|entry| {
            let tag = entry["tag_name"]
                .as_str()
                .filter(|tag| version::is_release(tag))?;
            let names: Vec<&str> = entry["assets"]
                .as_array()?
                .iter()
                .filter_map(|a| a["name"].as_str())
                .collect();
            let archive = names.iter().filter(|name| name.ends_with(".zip")).min()?;
            let sha = format!("{archive}.sha256");
            names.contains(&sha.as_str()).then(|| Release {
                version: tag.into(),
                date: entry["published_at"]
                    .as_str()
                    .unwrap_or_default()
                    .chars()
                    .take(10)
                    .collect(),
                notes: entry["body"].as_str().unwrap_or_default().into(),
                url: entry["html_url"].as_str().unwrap_or_default().into(),
                archive: (*archive).into(),
                sha,
                beta: entry["prerelease"] == true,
            })
        })
        .collect();
    found.sort_by_key(|release| std::cmp::Reverse(version::key(&release.version)));
    found
}

/// A checkout's marks of its release tags: the published pre-releases, and the published full releases (None: the
/// list names no release, so every tag counts).
pub fn marks(entries: &[Value]) -> (Vec<String>, Option<Vec<String>>) {
    let published = || {
        entries
            .iter()
            .filter(|entry| entry["draft"] != true && entry["tag_name"].is_string())
    };
    let tags = |keep: fn(&Value) -> bool| -> Vec<String> {
        published()
            .filter(|entry| keep(entry))
            .filter_map(|e| e["tag_name"].as_str().map(String::from))
            .collect()
    };
    let betas = tags(|entry| entry["prerelease"] == true);
    (betas, (!entries.is_empty()).then(|| tags(full)))
}

/// True when an update may go to `version`: any with Beta updates on; else not one of `betas`, and when the full
/// releases are known, one of them.
pub fn wanted(version: &str, beta_on: bool, betas: &[String], full: Option<&[String]>) -> bool {
    beta_on
        || (!betas.iter().any(|b| b == version)
            && full.is_none_or(|full| full.iter().any(|f| f == version)))
}

impl Release {
    pub fn to_json(&self) -> Value {
        serde_json::json!({"version": self.version, "date": self.date, "notes": self.notes, "url": self.url,
            "archive": self.archive, "sha": self.sha, "beta": self.beta})
    }

    pub fn from_json(one: &Value) -> Option<Release> {
        let text = |key: &str| one[key].as_str().map(String::from);
        Some(Release {
            version: text("version")?,
            date: text("date").unwrap_or_default(),
            notes: text("notes").unwrap_or_default(),
            url: text("url").unwrap_or_default(),
            archive: text("archive")?,
            sha: text("sha")?,
            beta: one["beta"] == true,
        })
    }
}

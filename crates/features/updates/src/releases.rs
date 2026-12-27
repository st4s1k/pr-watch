use std::path::Path;

use prw_core::releasefeed::ReleaseFeed;
use prw_core::HostError;
use prw_types::reposlug::RepoSlug;
use prw_types::version::Version;
use serde_json::Value;

use crate::system::{System, UpdateSystem};
use crate::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edition {
    App,
    Plus,
}

impl Edition {
    pub fn for_app(app: Option<&Path>) -> Self {
        let in_base_folder = app
            .and_then(Path::file_name)
            .is_some_and(|name| name == "PR Watch.app");
        if cfg!(feature = "plus") && !in_base_folder {
            Self::Plus
        } else {
            Self::App
        }
    }

    pub fn zip_name(self, tag: &str) -> String {
        match self {
            Self::App => format!("PR-Watch-{tag}.zip"),
            Self::Plus => format!("PR-Watch-Plus-{tag}.zip"),
        }
    }

    pub fn dmg_name(self, tag: &str) -> String {
        match self {
            Self::App => format!("PR-Watch-{tag}.dmg"),
            Self::Plus => format!("PR-Watch-Plus-{tag}.dmg"),
        }
    }
}

struct Assets {
    sha: String,
    sig: Option<String>,
}

pub struct Release {
    pub version: String,
    pub date: String,
    pub notes: String,
    pub url: String,
    pub archive: String,
    pub sha: String,
    pub sig: Option<String>,
    pub beta: bool,
}

impl Release {
    fn parsed(out: Result<String, HostError>) -> Result<Value, Error> {
        serde_json::from_str(&out?).map_err(Error::NotJson)
    }

    pub(crate) fn full(entry: &Value) -> bool {
        entry["draft"] != true && entry["prerelease"] != true && entry["tag_name"].is_string()
    }

    pub fn list(feed: &dyn ReleaseFeed, host: &str, repo: &str) -> Result<Vec<Value>, Error> {
        let slug: RepoSlug = repo.parse().map_err(|_| Error::NoUpstream)?;
        let mut entries = Self::parsed(feed.list(host, &slug))?
            .as_array()
            .cloned()
            .unwrap_or_default();
        if !entries.is_empty() && !entries.iter().any(Self::full) {
            if let Ok(latest) = Self::parsed(feed.latest(host, &slug)) {
                if Self::full(&latest) {
                    entries.push(latest);
                }
            }
        }
        Ok(entries)
    }

    fn from_entry(entry: &Value, tag: &str, archive: String, assets: Assets) -> Release {
        Release {
            version: tag.into(),
            date: entry["published_at"]
                .as_str()
                .unwrap_or_default()
                .chars()
                .take(10)
                .collect(),
            notes: entry["body"].as_str().unwrap_or_default().into(),
            url: entry["html_url"].as_str().unwrap_or_default().into(),
            archive,
            sha: assets.sha,
            sig: assets.sig,
            beta: entry["prerelease"] == true,
        }
    }

    fn verified_assets(entry: &Value, archive: &str) -> Option<Assets> {
        let sha = format!("{archive}.sha256");
        let sig = format!("{sha}.sig");
        let assets = entry["assets"].as_array()?;
        let has = |want: &str| {
            assets
                .iter()
                .any(|asset| asset["name"].as_str() == Some(want))
        };
        (has(archive) && has(&sha)).then(|| Assets {
            sha,
            sig: has(&sig).then_some(sig),
        })
    }

    pub fn updates(entries: &[Value], edition: Edition, system: System) -> Vec<Release> {
        let mut found: Vec<Release> = entries
            .iter()
            .filter(|entry| entry["draft"] != true)
            .filter_map(|entry| {
                let tag = entry["tag_name"]
                    .as_str()
                    .filter(|tag| Version::is_release(tag))?;
                let archive = system.archive_name(edition, tag);
                let assets = Self::verified_assets(entry, &archive)?;
                Some(Self::from_entry(entry, tag, archive, assets))
            })
            .collect();
        found.sort_by_key(|release| std::cmp::Reverse(Version::parse(&release.version)));
        found
    }

    pub fn dmg(entries: &[Value], edition: Edition) -> Result<Release, Option<String>> {
        let Some((tag, entry)) = entries
            .iter()
            .filter(|entry| Self::full(entry))
            .filter_map(|entry| {
                let tag = entry["tag_name"]
                    .as_str()
                    .filter(|tag| Version::is_release(tag))?;
                Some((tag, entry))
            })
            .max_by_key(|(tag, _)| Version::parse(tag))
        else {
            return Err(None);
        };
        let archive = edition.dmg_name(tag);
        match Self::verified_assets(entry, &archive) {
            Some(assets) => Ok(Self::from_entry(entry, tag, archive, assets)),
            None => Err(Some(tag.into())),
        }
    }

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
        (betas, (!entries.is_empty()).then(|| tags(Self::full)))
    }

    pub fn wanted(version: &str, beta_on: bool, betas: &[String], full: Option<&[String]>) -> bool {
        beta_on
            || (!betas.iter().any(|b| b == version)
                && full.is_none_or(|full| full.iter().any(|f| f == version)))
    }

    pub fn to_json(&self) -> Value {
        serde_json::json!({"version": self.version, "date": self.date, "notes": self.notes, "url": self.url,
            "archive": self.archive, "sha": self.sha, "sig": self.sig, "beta": self.beta})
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
            sig: text("sig"),
            beta: one["beta"] == true,
        })
    }
}

#[cfg(test)]
#[path = "tests/releases.rs"]
mod tests;

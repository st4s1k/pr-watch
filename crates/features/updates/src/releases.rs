use prw_core::branches::Branches;
use prw_core::version::Version;
use prw_core::GithubError;
use serde_json::Value;

use crate::Error;

pub struct Release {
    pub version: String,
    pub date: String,
    pub notes: String,
    pub url: String,
    pub archive: String,
    pub sha: String,
    pub beta: bool,
}

impl Release {
    fn parsed(out: Result<String, GithubError>) -> Result<Value, Error> {
        serde_json::from_str(&out?).map_err(Error::NotJson)
    }

    pub(crate) fn full(entry: &Value) -> bool {
        entry["draft"] != true && entry["prerelease"] != true && entry["tag_name"].is_string()
    }

    pub fn list(branches: &dyn Branches, host: &str, repo: &str) -> Result<Vec<Value>, Error> {
        let mut entries = Self::parsed(branches.release_list(host, repo))?
            .as_array()
            .cloned()
            .unwrap_or_default();
        if !entries.is_empty() && !entries.iter().any(Self::full) {
            if let Ok(latest) = Self::parsed(branches.latest_release(host, repo)) {
                if Self::full(&latest) {
                    entries.push(latest);
                }
            }
        }
        Ok(entries)
    }

    pub fn updates(entries: &[Value]) -> Vec<Release> {
        let mut found: Vec<Release> = entries
            .iter()
            .filter(|entry| entry["draft"] != true)
            .filter_map(|entry| {
                let tag = entry["tag_name"]
                    .as_str()
                    .filter(|tag| Version::is_release(tag))?;
                let names: Vec<&str> = entry["assets"]
                    .as_array()?
                    .iter()
                    .filter_map(|a| a["name"].as_str())
                    .collect();
                let archive = names
                    .iter()
                    .filter(|name| {
                        std::path::Path::new(name)
                            .extension()
                            .is_some_and(|e| e == "zip")
                    })
                    .min()?;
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
        found.sort_by_key(|release| std::cmp::Reverse(Version::parse(&release.version)));
        found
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

#[cfg(test)]
#[path = "tests/releases.rs"]
mod tests;

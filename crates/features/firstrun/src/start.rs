use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_types::statedir::StateDir;
use std::fs;

use prw_settings::file::ConfigFile;
use prw_settings::preset::Preset;
use prw_settings::repos::{self, RepoKey};
use prw_settings::{github, validate};
use serde_json::{json, Value};

pub struct Ask<'a> {
    pub host: &'a str,
    pub repos: &'a [String],
    pub review: bool,
    pub preset: Option<&'a Value>,
}

impl Ask<'_> {
    fn compose(&self, old: Option<Value>) -> Value {
        let mut raw = old.filter(Value::is_object).unwrap_or_else(|| json!({}));
        let before: Vec<Value> = raw["repos"].as_array().cloned().unwrap_or_default();
        let host = self.host.trim();
        let config = raw.clone();
        let fallback = repos::default_host(&config);
        raw["repos"] = self
            .repos
            .iter()
            .map(|repo| {
                let target = RepoKey::of(if host.is_empty() { &fallback } else { host }, repo);
                let mut entry = before
                    .iter()
                    .find(|entry| RepoKey::of_entry(entry, &config).as_ref() == Some(&target))
                    .cloned()
                    .unwrap_or_else(|| json!({"repo": repo}));
                if !host.is_empty()
                    && !host.eq_ignore_ascii_case("github.com")
                    && entry["host"].as_str().is_none_or(|h| h.trim().is_empty())
                {
                    entry["host"] = json!(host);
                }
                entry
            })
            .collect();
        if !raw["auto_review"].is_object() {
            raw["auto_review"] = json!({});
        }
        raw["auto_review"]["on"] = json!(self.review);
        raw
    }

    pub fn save_config(
        &self,
        state_dir: &StateDir,
        git: Option<&dyn Git>,
        account: Result<&dyn GitHost, &str>,
    ) -> Result<Vec<String>, Vec<String>> {
        let me = github::login_of(account, self.host)
            .map_err(|why| vec![format!("not signed in to {} ({why})", self.host)])?;
        let old = ConfigFile::of(state_dir)
            .read_raw()
            .map_err(|why| vec![why.to_string()])?;
        let mut raw = self.compose(old.clone());
        if let Some(preset) = self.preset {
            raw = Preset(preset).apply(&raw).0;
        }
        let (errors, clean) = validate(&raw, git, Some(account));
        if !errors.is_empty() {
            return Err(errors
                .iter()
                .map(|(_, why)| why.as_str().unwrap_or("not valid").to_string())
                .collect());
        }
        ConfigFile::of(state_dir)
            .save_merged(old.as_ref(), &clean, true, "the first run")
            .map_err(|why| vec![why.to_string()])?;
        let config = state_dir.config();
        let backup = config.with_extension("json.bak");
        if !backup.exists() {
            let _ = fs::copy(&config, &backup);
        }
        Ok(vec![
            "Settings saved".to_string(),
            format!("GitHub login OK ({me})"),
            "Repos readable".to_string(),
        ])
    }
}

pub struct Saved {
    pub repos: Vec<String>,
    pub review: Option<bool>,
}

impl Saved {
    pub fn of(state_dir: &StateDir) -> Option<Saved> {
        let raw = ConfigFile::of(state_dir).read_raw().ok().flatten()?;
        Some(Saved {
            repos: raw["repos"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|repo| repo["repo"].as_str().map(String::from))
                .collect(),
            review: raw["auto_review"]["on"].as_bool(),
        })
    }
}

#[cfg(test)]
#[path = "tests/start.rs"]
mod tests;

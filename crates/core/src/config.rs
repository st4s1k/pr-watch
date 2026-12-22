use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use serde::Deserialize;

use crate::configkept::{ConfigKept, ConfigReadError};
use crate::configlock::ConfigLock;
use crate::githost::GitHost;
use crate::login::LoginCache;
use crate::safefile::SafeFile;
use prw_types::clock;

use crate::cli::Cli;
use crate::environment::Environment;
use crate::githost::MergeMethod;
use crate::ConfigError;
use prw_types::reponame::RepoName;
use prw_types::reposlug::RepoSlug;
use prw_types::settings::{hours_in, hours_of, within, Repo};
use prw_types::statedir::StateDir;

const KEEP_LOGS_DAYS: u32 = 7;
const MERGED_KEEP: i64 = 86_400;
const STAY_OPEN: i64 = 30;
const SESSION_LIMIT: i64 = 30;
const CHECK_INTERVAL: u64 = 60;
const LEAST_CHECK_INTERVAL: u64 = 30;
const AFTER_HOURS_INTERVAL: u64 = 3600;
const LEAST_AFTER_HOURS_INTERVAL: u64 = 60;

#[derive(Clone)]
pub struct Settings(Arc<serde_json::Value>);

impl From<serde_json::Value> for Settings {
    fn from(config: serde_json::Value) -> Settings {
        Settings(Arc::new(config))
    }
}

impl Settings {
    pub fn of(state: &StateDir) -> Settings {
        Settings(Self::read(state))
    }

    pub fn backup(state: &StateDir) -> Result<Option<Settings>, ConfigError> {
        let saved = Self::load(&state.config().with_extension("json.bak"))?;
        Ok(saved.map(Settings::from))
    }

    pub fn put(
        state: &StateDir,
        path: &[&str],
        value: serde_json::Value,
    ) -> Result<(), ConfigError> {
        let (file, Some((last, parents))) = (state.config(), path.split_last()) else {
            return Err(ConfigError::NoSetting);
        };
        let _lock = ConfigLock::acquire(state).map_err(|why| ConfigError::NotSaved {
            path: file.clone(),
            why,
        })?;
        let saved = Self::load(&file)?;
        let mut config = saved.clone().unwrap_or_else(|| serde_json::json!({}));
        let mut at = &mut config;
        for name in parents {
            if !at[*name].is_object() {
                at[*name] = serde_json::json!({});
            }
            at = &mut at[*name];
        }
        at[*last] = value;
        if saved.as_ref() == Some(&config) {
            return Ok(());
        }
        let text = serde_json::to_string_pretty(&config).map_err(|why| ConfigError::Json {
            step: "config is not saved",
            why,
        })?;
        SafeFile::write(&file, format!("{text}\n").as_bytes())
            .map_err(|why| ConfigError::NotSaved { path: file, why })
    }

    fn load(file: &Path) -> Result<Option<serde_json::Value>, ConfigError> {
        let not_read = |why: String| ConfigError::NotRead {
            path: file.to_path_buf(),
            why,
        };
        let text = match fs::read_to_string(file) {
            Ok(text) => text,
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(why) => return Err(not_read(why.to_string())),
        };
        match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(good) if good.is_object() => Ok(Some(good)),
            Ok(_) => Err(not_read("it is not a JSON object".to_string())),
            Err(why) => Err(not_read(why.to_string())),
        }
    }

    fn read(state: &StateDir) -> Arc<serde_json::Value> {
        match ConfigKept::read(state) {
            Ok(good) => {
                Self::remember(state, Some(&good));
                good
            }
            Err(ConfigReadError::Io(why)) if why.kind() == std::io::ErrorKind::NotFound => {
                Self::remember(state, None);
                Arc::default()
            }
            Err(_) => Self::last_good(state)
                .or_else(|| Self::from_backup(state))
                .unwrap_or_default(),
        }
    }

    fn last_good(state: &StateDir) -> Option<Arc<serde_json::Value>> {
        let known = LAST_GOOD.lock().ok()?;
        known
            .iter()
            .find(|(folder, _)| folder == state)
            .map(|(_, good)| Arc::clone(good))
    }

    fn from_backup(state: &StateDir) -> Option<Arc<serde_json::Value>> {
        let Settings(good) = Self::backup(state).ok()??;
        Self::remember(state, Some(&good));
        Some(good)
    }

    fn remember(state: &StateDir, good: Option<&Arc<serde_json::Value>>) {
        let Ok(mut known) = LAST_GOOD.lock() else {
            return;
        };
        known.retain(|(folder, _)| folder != state);
        if let Some(good) = good {
            known.push((state.clone(), Arc::clone(good)));
        }
    }

    pub fn watched(&self) -> Vec<Repo> {
        self.entries()
            .filter_map(|entry| {
                let (slug, name) = Self::named(entry)?;
                Some(self.build(entry, slug, name))
            })
            .collect()
    }

    fn entries(&self) -> impl Iterator<Item = &serde_json::Value> {
        self.0["repos"].as_array().into_iter().flatten()
    }

    fn named(entry: &serde_json::Value) -> Option<(RepoSlug, RepoName)> {
        let slug: RepoSlug = entry["repo"].as_str()?.parse().ok()?;
        let name = entry["name"]
            .as_str()
            .and_then(|s| s.parse::<RepoName>().ok())
            .unwrap_or_else(|| slug.short_name());
        Some((slug, name))
    }

    fn build(&self, entry: &serde_json::Value, repo: RepoSlug, name: RepoName) -> Repo {
        #[cfg(test)]
        BUILT_REPOS.set(BUILT_REPOS.get() + 1);
        let text =
            |value: &serde_json::Value, key: &str| value[key].as_str().unwrap_or("").to_string();
        Repo {
            name,
            host: Some(text(entry, "host"))
                .filter(|h| !h.is_empty())
                .unwrap_or_else(|| text(&self.0, "github_host")),
            me: Some(text(entry, "me"))
                .filter(|m| !m.is_empty())
                .and_then(|raw| raw.parse::<prw_types::gitlogin::GitLogin>().ok()),
            folder: text(entry, "folder"),
            repo,
        }
    }

    pub fn auto_review(&self) -> bool {
        self.0["auto_review"]["on"].as_bool().unwrap_or(true)
    }

    pub fn repo_auto_review(&self, repo: &RepoName) -> bool {
        let name = repo.as_str();
        self.0["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|one| {
                one["name"].as_str() == Some(name)
                    || one["repo"]
                        .as_str()
                        .is_some_and(|full| full.rsplit('/').next() == Some(name))
            })
            .and_then(|one| one["auto_review"].as_bool())
            .unwrap_or(true)
    }

    pub fn repo_review_on(&self, repo: &RepoName) -> bool {
        self.auto_review() && self.repo_auto_review(repo) && !self.repo_review_none(repo)
    }

    pub fn private_review_starts(&self, repo: &RepoName) -> bool {
        self.repo_review_on(repo) && self.private_review()
    }

    fn repo_review_none(&self, repo: &RepoName) -> bool {
        let wanted = repo.as_str();
        let matches_repo = |name: &str| name == wanted || name.rsplit('/').next() == Some(wanted);
        let repo_level_none = self.0["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|one| {
                one["name"].as_str().is_some_and(matches_repo)
                    || one["repo"].as_str().is_some_and(matches_repo)
            })
            .and_then(|one| one["review_level"].as_str())
            == Some("none");
        let rule_level_none = self.0["rules"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|rule| {
                rule["repo"].as_str().is_some_and(matches_repo)
                    && rule["author"].as_str().unwrap_or("").is_empty()
                    && rule["group"].as_str().unwrap_or("").is_empty()
                    && rule["review_level"].as_str() == Some("none")
            });
        repo_level_none || rule_level_none
    }

    pub fn review_max_lines(&self) -> Option<u32> {
        self.0["auto_review"]["max_lines"]
            .as_u64()
            .filter(|n| *n > 0)
            .and_then(|n| u32::try_from(n).ok())
    }

    pub fn auto_reviewed(&self) -> BTreeSet<RepoName> {
        if !self.auto_review() {
            return BTreeSet::new();
        }
        self.watched()
            .into_iter()
            .map(|repo| repo.name)
            .filter(|name| self.repo_auto_review(name))
            .collect()
    }

    pub fn private_review(&self) -> bool {
        self.0["auto_review"]["mine"]["on"]
            .as_bool()
            .unwrap_or(true)
    }

    pub fn auto_fix(&self) -> bool {
        self.0["auto_fix"]["on"].as_bool().unwrap_or(true)
    }

    pub fn auto_push(&self) -> bool {
        self.0["auto_push"]["on"].as_bool().unwrap_or(true)
    }

    pub fn post_every_reply(&self) -> bool {
        self.0["post_every_reply"]["on"].as_bool().unwrap_or(true)
    }

    pub fn auto_rebase(&self) -> bool {
        self.0["auto_rebase"]["on"].as_bool().unwrap_or(false)
    }

    pub fn rebase_check(&self, name: &RepoName) -> String {
        let wanted = name.as_str();
        let mine = self.0["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|entry| {
                entry["name"].as_str().map_or_else(
                    || {
                        entry["repo"]
                            .as_str()
                            .and_then(|repo| repo.rsplit('/').next())
                            == Some(wanted)
                    },
                    |short| short == wanted,
                )
            });
        mine.and_then(|entry| entry["auto_rebase"]["check"].as_str())
            .unwrap_or_default()
            .trim()
            .to_string()
    }

    pub fn ask_reviewers(&self) -> bool {
        self.0["tickets"]["ask_reviewers"].as_bool().unwrap_or(true)
    }

    pub fn reviewer_group(&self, name: &RepoName) -> Option<(String, Vec<String>)> {
        let wanted = name.as_str();
        let config = &self.0;
        let own = config["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|entry| {
                entry["name"].as_str() == Some(wanted)
                    || entry["repo"].as_str().and_then(|r| r.rsplit('/').next()) == Some(wanted)
            })
            .find_map(|entry| entry["reviewer_group"].as_str().filter(|g| !g.is_empty()));
        let group = own.or_else(|| {
            config["default_reviewer_group"]
                .as_str()
                .filter(|g| !g.is_empty())
        })?;
        let logins = self.reviewer_groups().remove(group)?;
        (!logins.is_empty()).then(|| (group.to_string(), logins))
    }

    pub fn own_reviewer_group(&self, name: &RepoName) -> bool {
        let default = self.0["default_reviewer_group"].as_str();
        self.reviewer_group(name)
            .is_some_and(|(group, _)| default != Some(group.as_str()))
    }

    pub fn reviewer_groups(&self) -> BTreeMap<String, Vec<String>> {
        let groups = self.0["groups"].as_object().into_iter().flatten();
        groups
            .map(|(name, logins)| {
                let logins = logins.as_array().into_iter().flatten();
                let logins = logins.filter_map(|login| login.as_str().map(String::from));
                (name.clone(), logins.collect())
            })
            .collect()
    }

    pub fn ask_again(&self) -> bool {
        self.0["ask_again"]["on"].as_bool().unwrap_or(true)
    }

    pub fn auto_merge(&self) -> bool {
        self.0["auto_merge"]["on"].as_bool().unwrap_or(false)
    }

    pub fn merge_method(&self) -> MergeMethod {
        MergeMethod::deserialize(&self.0["auto_merge"]["method"]).unwrap_or(MergeMethod::Squash)
    }

    pub fn solve_conflicts(&self) -> bool {
        self.0["solve_conflicts"]["on"].as_bool().unwrap_or(true)
    }

    pub fn repo(&self, name: &RepoName) -> Option<Repo> {
        self.entries().find_map(|entry| {
            let (slug, own) = Self::named(entry)?;
            (own == *name).then(|| self.build(entry, slug, own))
        })
    }

    pub fn repo_with_login(&self, name: &RepoName, account: Option<&dyn GitHost>) -> Option<Repo> {
        self.repo(name)
            .map(|repo| Self::resolve_login(repo, account))
    }

    pub fn environments(&self, repo: &RepoName) -> Vec<Environment> {
        let wanted = repo.as_str();
        let entry = self.0["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|one| {
                one["name"].as_str() == Some(wanted)
                    || one["repo"].as_str().is_some_and(|full| {
                        full == wanted || full.rsplit('/').next() == Some(wanted)
                    })
            });
        entry
            .and_then(|one| one["environments"].as_array())
            .into_iter()
            .flatten()
            .filter_map(Environment::of)
            .filter(|one| one.problem().is_none())
            .collect()
    }

    pub fn repo_called(&self, name: &str) -> Option<Repo> {
        let all = self.watched();
        let full = |repo: &Repo| repo.repo.as_str() == name || repo.repo.name() == name;
        let found = all.iter().find(|repo| repo.name.as_str() == name);
        found
            .or_else(|| all.iter().find(|repo| full(repo)))
            .cloned()
    }

    pub fn merged_keep(&self) -> i64 {
        match self.0.get("merged_keep") {
            None => MERGED_KEEP,
            Some(value) => value.as_i64().unwrap_or(0).max(0),
        }
    }

    pub fn keep_logs_days(&self) -> u32 {
        self.0
            .get("keep_logs_days")
            .and_then(serde_json::Value::as_u64)
            .and_then(|days| u32::try_from(days).ok())
            .filter(|days| (1..=90).contains(days))
            .unwrap_or(KEEP_LOGS_DAYS)
    }

    pub fn session_minutes(&self) -> i64 {
        self.0["auto_review"]["session_minutes"]
            .as_i64()
            .filter(|minutes| *minutes > 0)
            .unwrap_or(SESSION_LIMIT)
    }

    pub fn stay_open_minutes(&self) -> i64 {
        self.0["auto_review"]["stay_open_minutes"]
            .as_i64()
            .filter(|minutes| *minutes >= 0)
            .unwrap_or(STAY_OPEN)
    }

    pub fn model_of(&self, cli: Cli, row: &str) -> (String, String) {
        let models = &self.0["auto_review"]["models"];
        let per_cli = &models[cli.word()][row];
        let legacy = if cli == Cli::Claude {
            &models[row]
        } else {
            &serde_json::Value::Null
        };
        let default = cli.provider().info().default_for(row);
        let pick = |name: &str, fallback: &str| {
            let from_cli = per_cli[name]
                .as_str()
                .filter(|text| !text.is_empty() && *text != "default");
            let from_legacy = legacy[name]
                .as_str()
                .filter(|text| !text.is_empty() && *text != "default");
            from_cli.or(from_legacy).unwrap_or(fallback).to_string()
        };
        (pick("model", default.model), pick("effort", default.effort))
    }

    pub fn setting(&self, key: &str) -> serde_json::Value {
        self.0[key].clone()
    }

    pub fn raw(&self) -> &serde_json::Value {
        &self.0
    }

    pub fn finishes_in_jira(&self) -> bool {
        self.0["tickets"]["finish_in_jira"]
            .as_bool()
            .unwrap_or(true)
    }

    pub fn hosts(&self) -> Vec<String> {
        let mut hosts: BTreeSet<String> = self
            .watched()
            .into_iter()
            .map(|repo| repo.host_or_default().to_string())
            .collect();
        if hosts.is_empty() {
            let legacy = self.0["github_host"].as_str().unwrap_or("").trim();
            hosts.insert(if legacy.is_empty() {
                "github.com".to_string()
            } else {
                legacy.to_string()
            });
        }
        hosts.into_iter().collect()
    }

    pub fn resolve_login(mut repo: Repo, account: Option<&dyn GitHost>) -> Repo {
        if repo.me.is_none() {
            if let Some(account) = account {
                if let Ok(login) =
                    LoginCache::resolve(repo.host_or_default(), account, clock::now())
                {
                    repo.me = Some(login);
                }
            }
        }
        repo
    }

    pub fn watched_with_logins(&self, account: Option<&dyn GitHost>) -> Vec<Repo> {
        let now = clock::now();
        self.watched()
            .into_iter()
            .map(|mut repo| {
                if repo.me.is_none() {
                    let host = repo.host_or_default();
                    repo.me = account.and_then(|a| LoginCache::resolve(host, a, now).ok());
                }
                repo
            })
            .collect()
    }

    pub fn github_host(&self) -> String {
        self.hosts()
            .into_iter()
            .next()
            .unwrap_or_else(|| "github.com".to_string())
    }

    pub fn working_hours(&self) -> Option<(u32, u32)> {
        hours_of(hours_in(&self.0))
    }

    pub fn working_at(&self, now: i64) -> bool {
        within(self.working_hours(), prw_types::clock::local_minutes(now))
    }

    pub fn check_interval(&self) -> u64 {
        self.interval("check_interval", CHECK_INTERVAL, LEAST_CHECK_INTERVAL)
    }

    pub fn after_hours_interval(&self) -> u64 {
        self.interval(
            "after_hours_interval",
            AFTER_HOURS_INTERVAL,
            LEAST_AFTER_HOURS_INTERVAL,
        )
    }

    fn interval(&self, key: &str, default: u64, least: u64) -> u64 {
        match self.0[key].as_u64().unwrap_or(default) {
            0 => 0,
            secs => secs.max(least),
        }
    }

    pub fn check_every(&self, now: i64) -> u64 {
        if self.working_at(now) {
            self.check_interval()
        } else {
            self.after_hours_interval()
        }
    }

    pub fn notifications_on(&self) -> bool {
        let setting = &self.0["notifications"];
        setting
            .as_bool()
            .or_else(|| setting["on"].as_bool())
            .unwrap_or(true)
    }

    pub fn tells_at(&self, now: i64) -> bool {
        self.notifications_on() && self.working_at(now)
    }
}

static LAST_GOOD: Mutex<Vec<(StateDir, Arc<serde_json::Value>)>> = Mutex::new(Vec::new());

#[cfg(test)]
thread_local! {
    static BUILT_REPOS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
fn reset_built_repos() {
    BUILT_REPOS.set(0);
}

#[cfg(test)]
fn built_repos() -> usize {
    BUILT_REPOS.get()
}

#[cfg(test)]
#[path = "tests/config.rs"]
mod tests;

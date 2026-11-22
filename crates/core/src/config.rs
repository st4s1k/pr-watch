//! `config.json`, the settings the page saves: `Settings::of` reads it into a `Settings`, keeping the last copy
//! that parsed, and `Settings::put` writes the one key a press changes. A function reads it once and borrows the
//! `Settings`; a loop reads it before it starts.
use std::collections::BTreeSet;
use std::fs;
use std::sync::Mutex;

use serde::Deserialize;

use crate::settings::{hours_of, within, Repo};
use crate::statedir::StateDir;
use crate::ConfigError;

const KEEP_LOGS_DAYS: u32 = 7;
const MERGED_KEEP: i64 = 86_400;
const STAY_OPEN: i64 = 30;
const SESSION_LIMIT: i64 = 30;

/// The settings of one read of `config.json`: the file's tree as saved, asked through its methods.
pub struct Settings(serde_json::Value);

impl From<serde_json::Value> for Settings {
    fn from(config: serde_json::Value) -> Settings {
        Settings(config)
    }
}

impl Settings {
    /// The settings as `config.json` holds them now: the one read of the file.
    pub fn of(state: &StateDir) -> Settings {
        Settings(Self::read(state))
    }

    /// Save one key of `config.json` (`path` names it, `["auto_review", "at_once", "prs"]`), keeping every other key as it
    /// is: written whole to a temp file and renamed over the config.
    pub fn put(
        state: &StateDir,
        path: &[&str],
        value: serde_json::Value,
    ) -> Result<(), ConfigError> {
        let (file, Some((last, parents))) = (state.config(), path.split_last()) else {
            return Err(ConfigError::NoSetting);
        };
        let mut config = Self::read(state);
        if !config.is_object() {
            config = serde_json::json!({});
        }
        let mut at = &mut config;
        for name in parents {
            if !at[*name].is_object() {
                at[*name] = serde_json::json!({});
            }
            at = &mut at[*name];
        }
        at[*last] = value;
        let text = serde_json::to_string_pretty(&config).map_err(|why| ConfigError::Json {
            step: "config is not saved",
            why,
        })?;
        let temp = file.with_extension("json.tmp");
        fs::write(&temp, format!("{text}\n"))
            .and_then(|()| fs::rename(&temp, &file))
            .map_err(|why| ConfigError::NotSaved { path: file, why })
    }

    fn read(state: &StateDir) -> serde_json::Value {
        let Ok(text) = fs::read_to_string(state.config()) else {
            Self::remember(state, None);
            return serde_json::Value::default();
        };
        match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(good) => {
                Self::remember(state, Some(&good));
                good
            }
            Err(_) => LAST_GOOD
                .lock()
                .ok()
                .and_then(|known| {
                    known
                        .iter()
                        .find(|(folder, _)| folder == state)
                        .map(|(_, good)| good.clone())
                })
                .unwrap_or_default(),
        }
    }

    /// Keep `good` as the folder's last good config; None: there is no config (the file is not there).
    fn remember(state: &StateDir, good: Option<&serde_json::Value>) {
        let Ok(mut known) = LAST_GOOD.lock() else {
            return;
        };
        known.retain(|(folder, _)| folder != state);
        if let Some(good) = good {
            known.push((state.clone(), good.clone()));
        }
    }

    /// The repos prw watches and who you are on each (the repo's own `me`, else the config's).
    pub fn watched(&self) -> Vec<Repo> {
        let config = &self.0;
        let text =
            |value: &serde_json::Value, key: &str| value[key].as_str().unwrap_or("").to_string();
        let (me, host) = (text(config, "me"), text(config, "github_host"));
        config["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|entry| {
                entry["repo"]
                    .as_str()
                    .is_some_and(|repo| repo.contains('/'))
            })
            .map(|entry| {
                let repo = text(entry, "repo");
                let name = Some(text(entry, "name")).filter(|name| !name.is_empty());
                Repo {
                    name: name.unwrap_or_else(|| repo.rsplit('/').next().unwrap_or("").to_string()),
                    host: Some(text(entry, "host"))
                        .filter(|h| !h.is_empty())
                        .unwrap_or_else(|| host.clone()),
                    me: Some(text(entry, "me"))
                        .filter(|m| !m.is_empty())
                        .unwrap_or_else(|| me.clone()),
                    folder: text(entry, "folder"),
                    repo,
                }
            })
            .collect()
    }

    /// The global Automatic review switch (`auto_review.on`): on unless the config says off.
    pub fn auto_review(&self) -> bool {
        self.0["auto_review"]["on"].as_bool().unwrap_or(true)
    }

    /// A repo's own Automatic review switch (`repos[].auto_review`): on unless it says off. The repo is found by its
    /// name, or by the last part of its address.
    pub fn repo_auto_review(&self, repo: &str) -> bool {
        self.0["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|one| {
                one["name"].as_str() == Some(repo)
                    || one["repo"]
                        .as_str()
                        .is_some_and(|full| full.rsplit('/').next() == Some(repo))
            })
            .and_then(|one| one["auto_review"].as_bool())
            .unwrap_or(true)
    }

    /// The short names of the watched repos Automatic review takes: none while the global switch is off, else each repo
    /// whose own switch is on.
    pub fn auto_reviewed(&self) -> BTreeSet<String> {
        if !self.auto_review() {
            return BTreeSet::new();
        }
        self.watched()
            .into_iter()
            .map(|repo| repo.name)
            .filter(|name| self.repo_auto_review(name))
            .collect()
    }

    /// The global Auto-fix switch (`auto_fix.on`): on unless the config says off.
    pub fn auto_fix(&self) -> bool {
        self.0["auto_fix"]["on"].as_bool().unwrap_or(true)
    }

    /// The global Auto-push switch (`auto_push.on`): on unless the config says off.
    pub fn auto_push(&self) -> bool {
        self.0["auto_push"]["on"].as_bool().unwrap_or(true)
    }

    /// The global Post every reply switch (`post_every_reply.on`): on unless the config says off.
    pub fn post_every_reply(&self) -> bool {
        self.0["post_every_reply"]["on"].as_bool().unwrap_or(true)
    }

    /// The global Auto-rebase switch (`auto_rebase.on`): off until the config says on.
    pub fn auto_rebase(&self) -> bool {
        self.0["auto_rebase"]["on"].as_bool().unwrap_or(false)
    }

    /// The command a repo's rebase runs in the PR's worktree before the push (`repos[].auto_rebase.check`); empty: none.
    pub fn rebase_check(&self, name: &str) -> String {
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
                            == Some(name)
                    },
                    |short| short == name,
                )
            });
        mine.and_then(|entry| entry["auto_rebase"]["check"].as_str())
            .unwrap_or_default()
            .trim()
            .to_string()
    }

    /// Ask for reviewers (`tickets.ask_reviewers`): on unless the config says off.
    pub fn ask_reviewers(&self) -> bool {
        self.0["tickets"]["ask_reviewers"].as_bool().unwrap_or(true)
    }

    /// The reviewer group of the repo `name` (its `reviewer_group`, else the config's `default_reviewer_group`): its name
    /// and logins from `groups`; none when no group is set or it has no logins.
    pub fn reviewer_group(&self, name: &str) -> Option<(String, Vec<String>)> {
        let config = &self.0;
        let own = config["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|entry| {
                entry["name"].as_str() == Some(name)
                    || entry["repo"].as_str().and_then(|r| r.rsplit('/').next()) == Some(name)
            })
            .find_map(|entry| entry["reviewer_group"].as_str().filter(|g| !g.is_empty()));
        let group = own.or_else(|| {
            config["default_reviewer_group"]
                .as_str()
                .filter(|g| !g.is_empty())
        })?;
        let logins: Vec<String> = config["groups"][group]
            .as_array()?
            .iter()
            .filter_map(|login| login.as_str().map(String::from))
            .collect();
        (!logins.is_empty()).then(|| (group.to_string(), logins))
    }

    /// Ask again after fixes (`ask_again.on`): on unless the config says off.
    pub fn ask_again(&self) -> bool {
        self.0["ask_again"]["on"].as_bool().unwrap_or(true)
    }

    /// The global Auto-merge switch (`auto_merge.on`): off until the config says on.
    pub fn auto_merge(&self) -> bool {
        self.0["auto_merge"]["on"].as_bool().unwrap_or(false)
    }

    /// How Auto-merge merges (`auto_merge.method`): squash unless the config says merge or rebase.
    pub fn merge_method(&self) -> &'static str {
        #[derive(Deserialize)]
        #[serde(rename_all = "lowercase")]
        enum Method {
            Merge,
            Rebase,
            Squash,
        }
        match Method::deserialize(&self.0["auto_merge"]["method"]).unwrap_or(Method::Squash) {
            Method::Merge => "merge",
            Method::Rebase => "rebase",
            Method::Squash => "squash",
        }
    }

    /// The global Solve conflicts switch (`solve_conflicts.on`): on unless the config says off.
    pub fn solve_conflicts(&self) -> bool {
        self.0["solve_conflicts"]["on"].as_bool().unwrap_or(true)
    }

    /// The watched repo whose short name is `name`.
    pub fn repo(&self, name: &str) -> Option<Repo> {
        self.watched().into_iter().find(|repo| repo.name == name)
    }

    /// The watched repo `name` points at: its short name, its full name (`team-orders`) or `owner/name`. The short
    /// name wins when two repos would share a word.
    pub fn repo_called(&self, name: &str) -> Option<Repo> {
        let all = self.watched();
        let full = |repo: &Repo| repo.repo == name || repo.repo.rsplit('/').next() == Some(name);
        let found = all.iter().find(|repo| repo.name == name);
        found
            .or_else(|| all.iter().find(|repo| full(repo)))
            .cloned()
    }

    /// "Merged PRs stay for": `merged_keep` in seconds, a day when the key is not there; 0 (Off, or not a number) shows none.
    pub fn merged_keep(&self) -> i64 {
        match self.0.get("merged_keep") {
            None => MERGED_KEEP,
            Some(value) => value.as_i64().unwrap_or(0).max(0),
        }
    }

    /// "Keep logs for N days": `keep_logs_days` (1 to 90), 7 when the file or the key is not there or not in range.
    pub fn keep_logs_days(&self) -> u32 {
        self.0
            .get("keep_logs_days")
            .and_then(serde_json::Value::as_u64)
            .and_then(|days| u32::try_from(days).ok())
            .filter(|days| (1..=90).contains(days))
            .unwrap_or(KEEP_LOGS_DAYS)
    }

    /// "Time limit per pass": `auto_review.session_minutes`, how long a pass may run; 30 when it is not set.
    pub fn session_minutes(&self) -> i64 {
        self.0["auto_review"]["session_minutes"]
            .as_i64()
            .filter(|minutes| *minutes > 0)
            .unwrap_or(SESSION_LIMIT)
    }

    /// "Open for questions": `auto_review.stay_open_minutes`, how long a review session stays open after its pass; 30 when
    /// it is not set. 0 closes it at once.
    pub fn stay_open_minutes(&self) -> i64 {
        self.0["auto_review"]["stay_open_minutes"]
            .as_i64()
            .filter(|minutes| *minutes >= 0)
            .unwrap_or(STAY_OPEN)
    }

    /// Settings › Model per kind: the `model` and the `effort` of the row `auto_review.models.<row>`. "" is Claude Code's
    /// own (the row says "default" or has no value), so the session gets no flag.
    pub fn model_of(&self, row: &str) -> (String, String) {
        let chosen = &self.0["auto_review"]["models"][row];
        let value = |name: &str| match chosen[name].as_str() {
            Some("default") | None => String::new(),
            Some(text) => text.to_string(),
        };
        (value("model"), value("effort"))
    }

    /// One key of `config.json` as it is saved; null when the file or the key is not there.
    pub fn setting(&self, key: &str) -> serde_json::Value {
        self.0[key].clone()
    }

    /// The GitHub host the config names; `github.com` when it names none.
    pub fn github_host(&self) -> String {
        self.0["github_host"]
            .as_str()
            .filter(|host| !host.is_empty())
            .unwrap_or("github.com")
            .to_string()
    }

    /// `working_hours` as minutes of the day, `from` and `to`. None: always working (off, or not set). Off (`on` false) is
    /// always working; hours with no `on` are on.
    pub fn working_hours(&self) -> Option<(u32, u32)> {
        hours_of(&self.0["working_hours"])
    }

    /// True when `now` (seconds since 1970) is inside the working hours of the settings; always, with none set.
    pub fn working_at(&self, now: i64) -> bool {
        within(self.working_hours(), crate::clock::local_minutes(now))
    }

    /// The Notifications switch (`notifications.on`, or a plain bool): on unless the settings say off.
    pub fn notifications_on(&self) -> bool {
        let setting = &self.0["notifications"];
        setting
            .as_bool()
            .or_else(|| setting["on"].as_bool())
            .unwrap_or(true)
    }
}

/// The last config.json of each state folder that parsed: a running prw goes on with it when the file is edited into
/// one that does not parse, until it parses again (the Settings page says why it does not).
static LAST_GOOD: Mutex<Vec<(StateDir, serde_json::Value)>> = Mutex::new(Vec::new());

#[cfg(test)]
#[path = "tests/config.rs"]
mod tests;

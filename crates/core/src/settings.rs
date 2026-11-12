//! The settings prw reads from `config.json` (the same file and keys the page saves). It writes only the key a press
//! on the page changes (`put_setting`).
use crate::statedir::StateDir;
use std::fs;
use std::sync::Mutex;

use serde::Deserialize;

const KEEP_LOGS_DAYS: u32 = 7;
const MERGED_KEEP: i64 = 86_400;
const STAY_OPEN: i64 = 30;
const SESSION_LIMIT: i64 = 30;

/// One repo of the config's `repos`: `repo` is `owner/name`, `name` its short name, `host` the GitHub host.
#[derive(Clone, Debug)]
pub struct Repo {
    pub repo: String,
    pub name: String,
    pub host: String,
    pub me: String,
    /// Your own clone of it (the repo's `folder`); empty: none set.
    pub folder: String,
}

impl StateDir {
    /// The repos prw watches and who you are on each (the repo's own `me`, else the config's), read only.
    pub fn watched(&self) -> Vec<Repo> {
        let config = self.config_value();
        let text =
            |value: &serde_json::Value, key: &str| value[key].as_str().unwrap_or("").to_string();
        let (me, host) = (text(&config, "me"), text(&config, "github_host"));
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
}

impl Repo {
    /// What `gh -R` takes: `host/owner/repo` on an Enterprise host, `owner/repo` on github.com.
    pub fn gh_arg(&self) -> String {
        if self.host.is_empty() || self.host == "github.com" {
            self.repo.clone()
        } else {
            format!("{}/{}", self.host, self.repo)
        }
    }

    /// Your folder of it: the one set with the repo (`~` is your home), else `~/Workspace/<name>`; none when it is not
    /// there.
    pub fn your_folder(&self) -> Option<std::path::PathBuf> {
        let home = crate::home::user_dir()?;
        let folder = match self.folder.strip_prefix("~/") {
            _ if self.folder.is_empty() => home
                .join("Workspace")
                .join(self.repo.rsplit('/').next().unwrap_or("")),
            Some(rest) => home.join(rest),
            None => std::path::PathBuf::from(&self.folder),
        };
        folder.is_dir().then_some(folder)
    }

    /// Your folder of it, or the line saying why there is none (not found, or gone since you set it).
    pub fn your_folder_or_why(&self) -> Result<std::path::PathBuf, String> {
        self.your_folder().ok_or_else(|| {
            if self.folder.is_empty() {
                format!(
                    "no folder of yours for {}: none at ~/Workspace/{}, and none set in the repo's card in Settings › Repos & rules",
                    self.name,
                    self.repo.rsplit('/').next().unwrap_or(&self.name)
                )
            } else {
                format!(
                    "your folder of {}, {}, is gone: set another in the repo's card in Settings › Repos & rules",
                    self.name, self.folder
                )
            }
        })
    }

    /// A repo known only by its host and its `owner/repo` (a link in a comment): its name is that, no login of yours, no folder.
    pub fn at(host: &str, repo: &str) -> Repo {
        Repo {
            repo: repo.into(),
            name: repo.into(),
            host: host.into(),
            me: String::new(),
            folder: String::new(),
        }
    }

    /// The GitHub host: the repo's own, else github.com.
    pub fn host_or_default(&self) -> &str {
        if self.host.is_empty() {
            "github.com"
        } else {
            &self.host
        }
    }

    /// The address of PR `number` on its host.
    pub fn pr_url(&self, number: u64) -> String {
        format!(
            "https://{}/{}/pull/{number}",
            self.host_or_default(),
            self.repo
        )
    }
}

impl StateDir {
    /// The global Auto-fix switch (`auto_fix.on`): on unless the config says off.
    pub fn auto_fix(&self) -> bool {
        self.config_value()["auto_fix"]["on"]
            .as_bool()
            .unwrap_or(true)
    }

    /// The global Auto-push switch (`auto_push.on`): on unless the config says off.
    pub fn auto_push(&self) -> bool {
        self.config_value()["auto_push"]["on"]
            .as_bool()
            .unwrap_or(true)
    }

    /// The global Post every reply switch (`post_every_reply.on`): on unless the config says off.
    pub fn post_every_reply(&self) -> bool {
        self.config_value()["post_every_reply"]["on"]
            .as_bool()
            .unwrap_or(true)
    }

    /// The global Auto-rebase switch (`auto_rebase.on`): off until the config says on.
    pub fn auto_rebase(&self) -> bool {
        self.config_value()["auto_rebase"]["on"]
            .as_bool()
            .unwrap_or(false)
    }

    /// The command a repo's rebase runs in the PR's worktree before the push (`repos[].auto_rebase.check`); empty: none.
    pub fn rebase_check(&self, name: &str) -> String {
        let config = self.config_value();
        let mine = config["repos"]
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
        self.config_value()["tickets"]["ask_reviewers"]
            .as_bool()
            .unwrap_or(true)
    }

    /// The reviewer group of the repo `name` (its `reviewer_group`, else the config's `default_reviewer_group`): its name
    /// and logins from `groups`; none when no group is set or it has no logins.
    pub fn reviewer_group(&self, name: &str) -> Option<(String, Vec<String>)> {
        let config = self.config_value();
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
        self.config_value()["ask_again"]["on"]
            .as_bool()
            .unwrap_or(true)
    }

    /// The global Auto-merge switch (`auto_merge.on`): off until the config says on.
    pub fn auto_merge(&self) -> bool {
        self.config_value()["auto_merge"]["on"]
            .as_bool()
            .unwrap_or(false)
    }

    /// How Auto-merge merges (`auto_merge.method`): squash unless the config says merge or rebase.
    pub fn merge_method(&self) -> &'static str {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "lowercase")]
        enum Method {
            Merge,
            Rebase,
            Squash,
        }
        match Method::deserialize(&self.config_value()["auto_merge"]["method"])
            .unwrap_or(Method::Squash)
        {
            Method::Merge => "merge",
            Method::Rebase => "rebase",
            Method::Squash => "squash",
        }
    }

    /// The global Solve conflicts switch (`solve_conflicts.on`): on unless the config says off.
    pub fn solve_conflicts(&self) -> bool {
        self.config_value()["solve_conflicts"]["on"]
            .as_bool()
            .unwrap_or(true)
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
        let config = self.config_value();
        match config.get("merged_keep") {
            None => MERGED_KEEP,
            Some(value) => value.as_i64().unwrap_or(0).max(0),
        }
    }

    /// "Keep logs for N days": `keep_logs_days` (1 to 90), 7 when the file or the key is not there or not in range.
    pub fn keep_logs_days(&self) -> u32 {
        self.config_value()
            .get("keep_logs_days")
            .and_then(serde_json::Value::as_u64)
            .and_then(|days| u32::try_from(days).ok())
            .filter(|days| (1..=90).contains(days))
            .unwrap_or(KEEP_LOGS_DAYS)
    }

    /// "Time limit per pass": `auto_review.session_minutes`, how long a pass may run; 30 when it is not set.
    pub fn session_minutes(&self) -> i64 {
        self.config_value()["auto_review"]["session_minutes"]
            .as_i64()
            .filter(|minutes| *minutes > 0)
            .unwrap_or(SESSION_LIMIT)
    }

    /// "Open for questions": `auto_review.stay_open_minutes`, how long a review session stays open after its pass; 30 when
    /// it is not set. 0 closes it at once.
    pub fn stay_open_minutes(&self) -> i64 {
        self.config_value()["auto_review"]["stay_open_minutes"]
            .as_i64()
            .filter(|minutes| *minutes >= 0)
            .unwrap_or(STAY_OPEN)
    }

    /// Settings › Model per kind: the `model` and the `effort` of the row `auto_review.models.<row>`. "" is Claude Code's
    /// own (the row says "default" or has no value), so the session gets no flag.
    pub fn model_of(&self, row: &str) -> (String, String) {
        let chosen = &self.config_value()["auto_review"]["models"][row];
        let value = |name: &str| match chosen[name].as_str() {
            Some("default") | None => String::new(),
            Some(text) => text.to_string(),
        };
        (value("model"), value("effort"))
    }

    /// One key of `config.json` as it is saved; null when the file or the key is not there.
    pub fn setting(&self, key: &str) -> serde_json::Value {
        self.config_value()[key].clone()
    }

    /// The GitHub host the config names; `github.com` when it names none.
    pub fn github_host(&self) -> String {
        self.setting("github_host")
            .as_str()
            .filter(|host| !host.is_empty())
            .unwrap_or("github.com")
            .to_string()
    }
}

/// The last config.json of each state folder that parsed: a running prw goes on with it when the file is edited into
/// one that does not parse, until it parses again (the Settings page says why it does not).
static LAST_GOOD: Mutex<Vec<(StateDir, serde_json::Value)>> = Mutex::new(Vec::new());

impl StateDir {
    fn config_value(&self) -> serde_json::Value {
        let Ok(text) = fs::read_to_string(self.config()) else {
            self.remember_config(None);
            return serde_json::Value::default();
        };
        match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(good) => {
                self.remember_config(Some(&good));
                good
            }
            Err(_) => LAST_GOOD
                .lock()
                .ok()
                .and_then(|known| {
                    known
                        .iter()
                        .find(|(folder, _)| folder == self)
                        .map(|(_, good)| good.clone())
                })
                .unwrap_or_default(),
        }
    }

    /// Keep `good` as the folder's last good config; None: there is no config (the file is not there).
    fn remember_config(&self, good: Option<&serde_json::Value>) {
        let Ok(mut known) = LAST_GOOD.lock() else {
            return;
        };
        known.retain(|(folder, _)| folder != self);
        if let Some(good) = good {
            known.push((self.clone(), good.clone()));
        }
    }

    /// `working_hours` as minutes of the day, `from` and `to`. None: always working (off, or not set). Off (`on` false) is
    /// always working; hours with no `on` are on.
    pub fn working_hours(&self) -> Option<(u32, u32)> {
        hours_of(&self.config_value()["working_hours"])
    }
}

/// The hours of one `working_hours` setting.
pub fn hours_of(setting: &serde_json::Value) -> Option<(u32, u32)> {
    let on = setting["on"]
        .as_bool()
        .unwrap_or(setting["from"].is_string());
    let minutes = |key: &str| {
        let (hour, minute) = setting[key].as_str()?.split_once(':')?;
        Some(hour.parse::<u32>().ok()? * 60 + minute.parse::<u32>().ok()?)
    };
    on.then(|| Some((minutes("from")?, minutes("to")?)))?
}

impl StateDir {
    /// True when `now` (seconds since 1970) is inside the working hours of the settings; always, with none set.
    pub fn working_at(&self, now: i64) -> bool {
        within(self.working_hours(), crate::clock::local_minutes(now))
    }
}

/// True inside `hours` at `minutes` since local midnight; hours that wrap past midnight hold at night.
pub fn within(hours: Option<(u32, u32)>, minutes: u32) -> bool {
    match hours {
        None => true,
        Some((from, to)) if from == to => true,
        Some((from, to)) if from < to => (from..to).contains(&minutes),
        Some((from, to)) => minutes >= from || minutes < to,
    }
}

impl StateDir {
    /// The Notifications switch (`notifications.on`, or a plain bool): on unless the settings say off.
    pub fn notifications_on(&self) -> bool {
        let setting = self.setting("notifications");
        setting
            .as_bool()
            .or_else(|| setting["on"].as_bool())
            .unwrap_or(true)
    }

    /// Save one key of `config.json` (`path` names it, `["auto_review", "at_once", "prs"]`), keeping every other key as it
    /// is: written whole to a temp file and renamed over the config.
    pub fn put_setting(&self, path: &[&str], value: serde_json::Value) -> Result<(), String> {
        let (file, Some((last, parents))) = (self.config(), path.split_last()) else {
            return Err("which setting?".into());
        };
        let mut config = self.config_value();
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
        let text = serde_json::to_string_pretty(&config).map_err(|why| why.to_string())?;
        let temp = file.with_extension("json.tmp");
        fs::write(&temp, format!("{text}\n"))
            .and_then(|()| fs::rename(&temp, &file))
            .map_err(|why| format!("{} is not saved: {why}", file.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::Repo;

    #[test]
    fn gh_takes_the_enterprise_host_before_the_name_but_not_github_com() {
        assert_eq!(
            Repo::at("ghe.acme.test", "acme/orders").gh_arg(),
            "ghe.acme.test/acme/orders"
        );
        assert_eq!(
            Repo::at("github.com", "acme/orders").gh_arg(),
            "acme/orders"
        );
    }
}

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::configkept::{ConfigKept, ConfigReadError};
use prw_core::configlock::ConfigLock;
use prw_core::githost::GitHost;
use prw_core::log::{self, Logs};
use prw_core::safefile::SafeFile;
use prw_types::computer::Computer;
use prw_types::loads::{Load, Loads};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::changes::Changes;
use crate::defaults::Defaults;
use crate::merge::Merge;
use crate::workinghours::WorkingHours;
use crate::{fields, Error};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConfigProblem {
    pub text: String,
    pub has_backup: bool,
    pub path: PathBuf,
}

impl ConfigProblem {
    pub fn json(&self) -> Value {
        json!({
            "text": self.text,
            "hasBackup": self.has_backup,
            "path": self.path,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutoReviewHours {
    pub on: bool,
    pub active: bool,
    pub text: String,
    pub from: String,
    pub to: String,
    pub after_every: i64,
}

impl Default for AutoReviewHours {
    fn default() -> Self {
        Self {
            on: false,
            active: true,
            text: String::new(),
            from: String::new(),
            to: String::new(),
            after_every: 3600,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AutoReview {
    pub enabled: bool,
    pub max_lines: Option<u64>,
    pub max_per_day: Option<u64>,
    pub today: u32,
    pub hours: AutoReviewHours,
}

impl AutoReview {
    pub fn json(&self) -> Value {
        json!({
            "enabled": self.enabled,
            "maxLines": self.max_lines,
            "maxPerDay": self.max_per_day,
            "today": self.today,
            "hours": {
                "on": self.hours.on,
                "active": self.hours.active,
                "text": self.hours.text,
                "from": self.hours.from,
                "to": self.hours.to,
                "afterEvery": self.hours.after_every,
            },
        })
    }
}

pub struct ConfigFile<'a> {
    state_dir: &'a StateDir,
}

impl<'a> ConfigFile<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    fn bytes(&self) -> std::io::Result<Option<Vec<u8>>> {
        match fs::read(self.state_dir.config()) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(why) => Err(why),
        }
    }

    pub fn stamp_of(bytes: Option<&[u8]>) -> String {
        let mut hasher = DefaultHasher::new();
        bytes.hash(&mut hasher);
        format!("{:016x}", hasher.finish())
    }

    pub fn stamp(&self) -> String {
        Self::stamp_of(self.bytes().ok().flatten().as_deref())
    }

    pub fn read_stamped(&self) -> (String, Result<Option<Value>, Error>) {
        Loads::note(Load::Config);
        let bytes = self.bytes();
        let stamp = Self::stamp_of(bytes.as_ref().ok().and_then(|found| found.as_deref()));
        let raw = match bytes {
            Ok(bytes) => Self::parsed(bytes),
            Err(why) => Err(ConfigReadError::Io(why).into()),
        };
        (stamp, raw)
    }

    fn parsed(bytes: Option<Vec<u8>>) -> Result<Option<Value>, Error> {
        Ok(bytes.map(|bytes| ConfigKept::parsed(&bytes)).transpose()?)
    }

    pub fn read_raw(&self) -> Result<Option<Value>, Error> {
        Ok(ConfigKept::read_if_there(self.state_dir)?.map(|raw| (*raw).clone()))
    }

    pub fn read_or_empty(&self) -> Value {
        self.read_raw().ok().flatten().unwrap_or_default()
    }

    pub fn read_or_empty_stamped(&self) -> (String, Value) {
        let (stamp, raw) = self.read_stamped();
        (stamp, raw.ok().flatten().unwrap_or_default())
    }

    pub fn problem(&self) -> Option<ConfigProblem> {
        self.broken().map(|text| ConfigProblem {
            text,
            has_backup: self.state_dir.config().with_extension("json.bak").exists(),
            path: self.state_dir.config(),
        })
    }

    pub fn broken(&self) -> Option<String> {
        self.read_raw().err().map(|why| why.to_string())
    }

    pub fn expand(path: &str) -> PathBuf {
        Computer::expand_home(path)
    }

    pub fn moved(raw: &Value) -> Value {
        let mut found = raw.clone();
        let Some(map) = found.as_object_mut() else {
            return found;
        };
        for key in [
            "notifications",
            "auto_approve",
            "suggest_conflicts",
            "investigate_checks",
        ] {
            if let Some(on) = map.get(key).and_then(Value::as_bool) {
                map.insert(key.into(), json!({"on": on}));
            }
        }
        if let Some(review) = map.get_mut("auto_review").and_then(Value::as_object_mut) {
            if let Some(enabled) = review.remove("enabled") {
                review.entry("on").or_insert(enabled);
            }
            if let Some(models) = review.get_mut("models").and_then(Value::as_object_mut) {
                let legacy_keys: Vec<String> = models
                    .keys()
                    .filter(|key| Cli::parse(key).is_none())
                    .cloned()
                    .collect();
                if !legacy_keys.is_empty() {
                    let legacy: Vec<(String, Value)> = legacy_keys
                        .into_iter()
                        .filter_map(|key| models.remove(&key).map(|value| (key, value)))
                        .collect();
                    let claude = models
                        .entry(Cli::Claude.word())
                        .or_insert_with(|| json!({}));
                    if !claude.is_object() {
                        *claude = json!({});
                    }
                    if let Some(claude_map) = claude.as_object_mut() {
                        for (key, value) in legacy {
                            claude_map.entry(key).or_insert(value);
                        }
                    }
                }
            }
        }
        let hours = WorkingHours::saved(raw);
        if !hours.as_object().is_none_or(serde_json::Map::is_empty) {
            let mut hours = hours.clone();
            hours["on"] = json!(WorkingHours::is_on(raw));
            if let Some(review) = map.get_mut("auto_review").and_then(Value::as_object_mut) {
                review.remove("hours");
            }
            map.insert("working_hours".into(), hours);
        }
        found
    }

    pub fn by(word: &str) -> String {
        std::env::var("PR_WATCH_BY")
            .ok()
            .filter(|by| !by.is_empty())
            .unwrap_or_else(|| format!("prw {word}"))
    }

    pub fn open(&self) -> Result<Value, Error> {
        Ok(self.read_raw()?.unwrap_or_else(|| json!({})))
    }

    pub fn put(raw: &mut Value, path: &[&str], value: Value) {
        let mut at = raw;
        for name in path {
            if !at.is_object() {
                *at = json!({});
            }
            at = &mut at[*name];
        }
        *at = value;
    }

    fn parent_map_mut<'b>(
        raw: &'b mut Value,
        parents: &[&str],
    ) -> Option<&'b mut serde_json::Map<String, Value>> {
        let mut at = raw;
        for name in parents {
            at = at.get_mut(*name)?;
        }
        at.as_object_mut()
    }

    pub fn remove(raw: &mut Value, path: &[&str]) {
        let Some((last, parents)) = path.split_last() else {
            return;
        };
        if let Some(map) = Self::parent_map_mut(raw, parents) {
            map.remove(*last);
        }
    }

    pub fn prune_empty(raw: &mut Value, path: &[&str]) {
        let Some((last, parents)) = path.split_last() else {
            return;
        };
        if let Some(map) = Self::parent_map_mut(raw, parents) {
            if map
                .get(*last)
                .and_then(Value::as_object)
                .is_some_and(serde_json::Map::is_empty)
            {
                map.remove(*last);
            }
        }
    }

    fn read_direct(&self) -> Result<Option<Value>, Error> {
        Self::parsed(self.bytes().map_err(ConfigReadError::Io)?)
    }

    fn lock(&self) -> Result<ConfigLock, Error> {
        ConfigLock::acquire(self.state_dir).map_err(|why| Error::NotSaved {
            path: self.state_dir.config(),
            why,
        })
    }

    pub fn edit<T>(
        &self,
        backup: bool,
        by: &str,
        change: impl FnOnce(&mut Value) -> Result<(bool, T), Error>,
    ) -> Result<T, Error> {
        let lock = self.lock()?;
        let mut raw = self.read_direct()?.unwrap_or_else(|| json!({}));
        let (changed, found) = change(&mut raw)?;
        if changed {
            self.save_locked(&raw, backup, by, &lock)?;
        }
        Ok(found)
    }

    pub fn key(&self, path: &[&str], value: Value, who: &str) -> Result<(), Error> {
        self.edit(false, who, |raw| {
            Self::put(raw, path, value);
            Ok((true, ()))
        })
    }

    pub fn save(&self, clean: &Value, backup: bool, by: &str) -> Result<(), Error> {
        let lock = self.lock()?;
        self.save_locked(clean, backup, by, &lock)
    }

    pub fn save_merged(
        &self,
        before: Option<&Value>,
        form: &Value,
        backup: bool,
        by: &str,
    ) -> Result<(), Error> {
        let lock = self.lock()?;
        let merged = match self.read_direct()? {
            Some(fresh) => Merge::of(before.unwrap_or(&json!({})), form).onto(&fresh),
            None => form.clone(),
        };
        self.save_locked(&merged, backup, by, &lock)
    }

    fn save_locked(
        &self,
        clean: &Value,
        backup: bool,
        by: &str,
        _lock: &ConfigLock,
    ) -> Result<(), Error> {
        let file = self.state_dir.config();
        let old = self.read_direct();
        if backup && file.exists() {
            let target = if old.is_ok() { "bak" } else { "broken" };
            let bytes = fs::read(&file).map_err(Error::NoBackup)?;
            SafeFile::write_private(&file.with_extension(format!("json.{target}")), &bytes)
                .map_err(Error::NoBackup)?;
        }
        let mut written = clean.clone();
        if let Some(map) = written.as_object_mut() {
            map.remove("state_dir");
        }
        let text = serde_json::to_string_pretty(&written).map_err(|why| Error::Json {
            step: "settings are not saved",
            why,
        })?;
        SafeFile::write_private(&file, format!("{text}\n").as_bytes()).map_err(|why| {
            Error::NotSaved {
                path: file.clone(),
                why,
            }
        })?;
        if let Ok(Some(old)) = old {
            let said = Changes::between(&old, clean).said();
            if !said.is_empty() {
                let said = if said.chars().count() <= 900 {
                    said
                } else {
                    format!("{}…", said.chars().take(899).collect::<String>())
                };
                Logs::new(self.state_dir)
                    .line(log::SETTINGS, &format!("config changed: {said} ({by})"));
            }
        }
        Ok(())
    }

    fn repo_dir() -> Option<String> {
        let exe = std::env::current_exe().ok()?;
        exe.ancestors()
            .find(|folder| folder.join("skills-prw").is_dir())
            .map(|folder| folder.to_string_lossy().into_owned())
    }

    fn login(config: &Value, account: Option<&dyn GitHost>) -> Result<String, Error> {
        if let Some(me) = config["me"]
            .as_str()
            .map(str::trim)
            .filter(|text| !text.is_empty())
        {
            return Ok(me.to_string());
        }
        let settings = Settings::from(config.clone());
        if let Some(me) = settings.watched().into_iter().find_map(|repo| repo.me) {
            return Ok(me.to_string());
        }
        if let Some(account) = account {
            let mut last_err = None;
            for host in settings.hosts() {
                match account.login(&host) {
                    Ok(login) => return Ok(login.to_string()),
                    Err(unread) => last_err = Some(unread.why),
                }
            }
            if let Some(why) = last_err {
                return Err(Error::Refused(why));
            }
        }
        Err(Error::Refused("no GitHub login found".into()))
    }

    pub fn get(&self, key: &str, account: Option<&dyn GitHost>) -> Result<String, Error> {
        let raw = self
            .read_raw()?
            .ok_or_else(|| Error::NoConfigAt(self.state_dir.config()))?;
        let config = Defaults::expanded(&Self::moved(&raw));
        if key == "me" {
            return Ok(format!("{}\n", Self::login(&config, account)?));
        }
        if key == "services" {
            return Ok(config["repos"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|repo| repo["repo"].as_str().is_some())
                .fold(String::new(), |mut out, repo| {
                    out.push_str(&crate::repos::shown_name(repo));
                    out.push('\n');
                    out
                }));
        }
        let value = match key {
            "state_dir" => Value::String(self.state_dir.to_string_lossy().into_owned()),
            "repo_dir" => {
                Value::String(Self::repo_dir().ok_or("the install's folder is not found")?)
            }
            "tickets_dir" => Value::String(
                Self::expand(config["tickets_dir"].as_str().unwrap_or(""))
                    .to_string_lossy()
                    .into_owned(),
            ),
            "reference_repos" => Value::Array(
                config["reference_repos"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(|p| Value::String(Self::expand(p).to_string_lossy().into_owned()))
                    .collect(),
            ),
            other => config
                .get(other)
                .cloned()
                .ok_or_else(|| Error::Refused(format!("no such setting: {other}")))?,
        };
        Ok(match &value {
            Value::Array(list) if list.iter().all(Value::is_string) => list
                .iter()
                .filter_map(Value::as_str)
                .fold(String::new(), |mut out, item| {
                    out.push_str(item);
                    out.push('\n');
                    out
                }),
            Value::String(text)
                if !text.is_empty() && prw_core::redact::Redact::is_secret_key(key) =>
            {
                format!("{}\n", prw_core::redact::Redact::BLANK)
            }
            Value::String(text) => format!("{text}\n"),
            other => format!("{other}\n"),
        })
    }

    pub fn answer(&self, git: Option<&dyn prw_core::git::Git>) -> Value {
        let (stamp, read) = self.read_stamped();
        let (broke, raw) = match read {
            Ok(raw) => (None, raw),
            Err(why) => (Some(why.to_string()), None),
        };
        let file = self.state_dir.config();
        let errors = raw.as_ref().map_or_else(
            || json!({}),
            |raw| Value::Object(crate::check::validate(raw, git, None).0),
        );
        json!({
            "config": raw.as_ref().map(Self::moved), "broken": broke, "path": file,
            "home": Computer::user_dir().map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default(),
            "stateDir": self.state_dir,
            "defaults": Defaults::page(), "rules": fields::page(),
            "permissionRules": crate::permissions::Permissions::rules_as_json(), "errors": errors,
            "stamp": stamp,
        })
    }

    pub fn auto_review(&self, today: u32, minutes: u32, after_every: u64) -> AutoReview {
        let raw = self.read_raw().ok().flatten().unwrap_or_default();
        let own = &raw["auto_review"];
        let hours = WorkingHours::of(&raw);
        let (_, active) = hours.now(minutes);
        AutoReview {
            enabled: own["on"].as_bool().unwrap_or(true),
            max_lines: own["max_lines"].as_u64(),
            max_per_day: own["max_per_day"].as_u64(),
            today,
            hours: AutoReviewHours {
                on: hours.on,
                active,
                text: hours.text(active, minutes),
                from: hours.from,
                to: hours.to,
                after_every: i64::try_from(after_every).unwrap_or(0),
            },
        }
    }
}

#[cfg(test)]
#[path = "tests/file.rs"]
pub(crate) mod tests;

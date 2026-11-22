//! What a press of Settings does, from the page's buttons (POST /api/action) or from prw's words (`<switch>-on`,
//! `auto-review-hours`): a check interval, the working hours, What's new and a repo's Automatic review switch, and the
//! switches by their ids. A button comes typed, with its own fields (prw-core's `SettingsButton`). Each answers
//! `(ok, message)`.

use prw_core::action::{Hours, SettingsButton};
use prw_core::statedir::StateDir;
use serde_json::{json, Value};

use crate::fields::{broken, field, whole};
use crate::file::ConfigFile;
use crate::rows::Rows;
use crate::switches::Switch;
use crate::workinghours::WorkingHours;
use crate::{pattern, Error};

/// 60 -> "1 min", 3600 -> "1 h", 0 -> "manual".
pub fn interval_text(seconds: i64) -> String {
    match seconds {
        0 => "manual".into(),
        n if n % 3600 == 0 => format!("{} h", n / 3600),
        n if n % 60 == 0 => format!("{} min", n / 60),
        n => format!("{n} s"),
    }
}

/// One press of Settings, on the page (POST /api/action) or by a prw word: the state folder, and who pressed, for the
/// settings' history.
pub struct Press<'a> {
    pub state_dir: &'a StateDir,
    pub by: String,
}

impl Press<'_> {
    /// A button that is no switch.
    pub fn button(&self, button: SettingsButton) -> (bool, String) {
        said(match button {
            SettingsButton::Interval { after, seconds } => self.interval(after, seconds),
            SettingsButton::Hours { from, to, on } => self.hours(from, to, on),
            SettingsButton::WhatsNew { on } => self.whats_new(on),
        })
    }

    /// The working hours' picker and switch: a time left out (empty) keeps the saved one, and so does `on` left out.
    fn hours(&self, from: &str, to: &str, on: Option<bool>) -> Result<String, Error> {
        self.need_config()?;
        self.put_hours((from, to), on)
            .map_err(|why| Error::Refused(format!("Not saved: {why}")))
    }

    /// A switch by its word, `<id>-on`, `<id>-off` or `repo-<id>-on|off` on `repo`: None when the word names no
    /// switch.
    pub fn switch(&self, word: &str, repo: &str) -> Option<(bool, String)> {
        let (rest, repo) = match word.strip_prefix("repo-") {
            Some(rest) => (rest, Some(repo)),
            None => (word, None),
        };
        let (switch, on) = Switch::of_word(rest)?;
        Some(said(self.flip(switch, on, repo)))
    }

    fn need_config(&self) -> Result<(), Error> {
        match ConfigFile::of(self.state_dir).read_raw()? {
            Some(_) => Ok(()),
            None => Err(Error::NoConfig),
        }
    }

    /// A header preset or the panel's duration: `check_interval`, or with `after` the after-hours one.
    fn interval(&self, after: bool, seconds: Option<i64>) -> Result<String, Error> {
        let key = if after {
            "after_hours_interval"
        } else {
            "check_interval"
        };
        let rule = field(key).ok_or("which interval?")?;
        let Some(seconds) = seconds.filter(|n| broken(rule, &json!(n)).is_none()) else {
            return Err(rule.rule.into());
        };
        self.need_config()?;
        let said = if key == "check_interval" {
            if seconds == 0 {
                "manual checking".to_string()
            } else {
                format!("checking every {}", interval_text(seconds))
            }
        } else {
            format!(
                "after hours: {}",
                if seconds == 0 {
                    "manual, only Check now checks".to_string()
                } else {
                    format!("checking every {}", interval_text(seconds))
                }
            )
        };
        let saved = ConfigFile::of(self.state_dir)
            .read_raw()?
            .unwrap_or_default();
        if saved.get(key).and_then(whole) == Some(seconds) {
            return Ok(said);
        }
        ConfigFile::of(self.state_dir).key(&[key], json!(seconds), &ConfigFile::by("interval"))?;
        Ok(said)
    }

    /// What's new's "Don't show this after updates" and Settings' switch: `update_show_whats_new`.
    fn whats_new(&self, on: Option<bool>) -> Result<String, Error> {
        let on = on.ok_or("on: true or false")?;
        self.need_config()?;
        ConfigFile::of(self.state_dir).key(
            &["update_show_whats_new"],
            json!(on),
            &ConfigFile::by("What's new"),
        )?;
        Ok(if on {
            "What's new opens after an update"
        } else {
            "after an update: a short note, not What's new"
        }
        .into())
    }

    /// Flip a switch everywhere, or (`repo`) a repo's own Automatic review switch. Answers the line to print.
    pub fn flip(&self, switch: &Switch, on: bool, repo: Option<&str>) -> Result<String, Error> {
        let Some(name) = repo else {
            ConfigFile::of(self.state_dir).key(switch.path, json!(on), &self.by)?;
            let said = if on && !switch.short.is_empty() {
                format!("{} on. {}", switch.name, switch.short)
            } else {
                format!("{} {}", switch.name, if on { "on" } else { "off" })
            };
            return Ok(said);
        };
        if switch.id != "auto-review" {
            return Err(Error::Refused(format!(
                "{} has no switch per repo",
                switch.name
            )));
        }
        let mut raw = ConfigFile::of(self.state_dir).open()?;
        let hit = raw["repos"].as_array_mut().and_then(|repos| {
            repos
                .iter_mut()
                .find(|entry| entry["name"] == json!(name) || entry["repo"] == json!(name))
        });
        let Some(entry) = hit else {
            return Err(Error::UnknownRepo(name.to_string()));
        };
        match (entry.as_object_mut(), on) {
            (Some(map), true) => map.remove("auto_review"),
            (Some(map), false) => map.insert("auto_review".into(), json!(false)),
            (None, _) => None,
        };
        ConfigFile::of(self.state_dir).save(&raw, false, &self.by)?;
        Ok(format!(
            "{} {} for {name}",
            switch.name,
            if on { "on" } else { "off" }
        ))
    }

    /// `short` as a name the settings accept (letters, digits, `_`, `-`): a dot becomes a dash and the dashes at the ends
    /// go, so `.github` is `github` and `docs.site` is `docs-site`.
    fn fitting_name(short: &str) -> String {
        let dashed: String = short
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        dashed.trim_matches('-').to_string()
    }

    /// Watch `repo` (owner/name) with the defaults: one `{"repo": ...}` entry, every other key left out, except a `name`
    /// when the repo's short name has a dot (`.github`) that a name cannot hold. A repo already watched (case ignored)
    /// is said so and nothing is written; a short name another repo holds is refused.
    pub fn add_repo(&self, repo: &str) -> Result<String, Error> {
        self.need_config()?;
        let repo = repo.trim();
        if !pattern::REPO.fits(repo) {
            return Err(Error::Refused("Name it as owner/name.".into()));
        }
        let mut raw = ConfigFile::of(self.state_dir).open()?;
        let mut entries = raw["repos"].as_array().cloned().unwrap_or_default();
        let held = |entry: &Value| entry["repo"].as_str().unwrap_or("").to_string();
        if entries
            .iter()
            .any(|entry| held(entry).eq_ignore_ascii_case(repo))
        {
            return Ok(format!("{repo} is watched already"));
        }
        let short = |repo: &str| repo.rsplit('/').next().unwrap_or("").to_string();
        let names: Vec<String> = entries
            .iter()
            .map(|entry| match entry["name"].as_str() {
                Some(name) if !name.is_empty() => name.to_string(),
                _ => short(&held(entry)),
            })
            .collect();
        let fitting = Self::fitting_name(&short(repo));
        if let Some(problem) = Rows::repo_problem(repo, &fitting, "", &names) {
            return Err(Error::Refused(problem));
        }
        let mut entry = json!({"repo": repo});
        if fitting != short(repo) {
            entry["name"] = json!(fitting);
        }
        entries.push(entry);
        ConfigFile::put(&mut raw, &["repos"], json!(entries));
        ConfigFile::of(self.state_dir).save(&raw, true, &self.by)?;
        Ok(format!("{repo} added"))
    }

    /// `auto-review-hours <from> <to>` or `on` or `off`: the working hours, local time, 24 h.
    pub fn hours_said(&self, said: Hours) -> Result<String, Error> {
        match said {
            Hours::On => self.put_hours(("", ""), Some(true)),
            Hours::Off => self.put_hours(("", ""), Some(false)),
            Hours::Window { from, to } => self.put_hours((from, to), Some(true)),
        }
    }

    /// The working hours as the page's picker says them (`from`, `to`, `on`): an empty time keeps the saved one, a switch
    /// left out (`None`) keeps the switch. A wrong time saves nothing.
    pub fn put_hours(&self, (from, to): (&str, &str), on: Option<bool>) -> Result<String, Error> {
        let raw = ConfigFile::of(self.state_dir).open()?;
        let saved = WorkingHours::of(&raw);
        let time = |given: &str, kept: String| {
            if given.trim().is_empty() {
                Ok(kept)
            } else {
                pattern::hhmm(given).ok_or(Error::Refused(
                    "a time of day, 24 h (HH:MM, e.g. 08:00)".into(),
                ))
            }
        };
        let (from, to) = (time(from, saved.from)?, time(to, saved.to)?);
        let on = on.unwrap_or(saved.on);
        ConfigFile::of(self.state_dir).key(
            &["working_hours"],
            json!({"on": on, "from": from, "to": to}),
            &self.by,
        )?;
        Ok(if on {
            format!("Working hours: {}", WorkingHours { from, to, on }.window())
        } else {
            "Working hours off: it works at any hour".into()
        })
    }
}

fn said(result: Result<String, Error>) -> (bool, String) {
    match result {
        Ok(message) => (true, message),
        Err(why) => (false, why.to_string()),
    }
}

#[cfg(test)]
#[path = "tests/actions.rs"]
mod tests;

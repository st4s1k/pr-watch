use prw_action::action::{Hours, SettingsButton};
use prw_types::statedir::StateDir;
use serde_json::json;

use crate::fields::{broken, field, whole};
use crate::file::ConfigFile;
use crate::repos;
use crate::rows::Rows;
use crate::switches::Switch;
use crate::workinghours::WorkingHours;
use crate::{pattern, Error};

pub fn interval_text(seconds: i64) -> String {
    match seconds {
        0 => "Manual".into(),
        n if n % 3600 == 0 => format!("{} h", n / 3600),
        n if n % 60 == 0 => format!("{} min", n / 60),
        n => format!("{n} s"),
    }
}

pub struct Press<'a> {
    pub state_dir: &'a StateDir,
    pub by: String,
}

impl Press<'_> {
    pub fn button(&self, button: SettingsButton) -> (bool, String) {
        said(match button {
            SettingsButton::Interval { after, seconds } => self.interval(after, seconds),
            SettingsButton::Hours { from, to, on } => self.hours(from, to, on),
            SettingsButton::WhatsNew { on } => self.whats_new(on),
        })
    }

    fn hours(&self, from: &str, to: &str, on: Option<bool>) -> Result<String, Error> {
        self.put_hours(from, to, on)
            .map_err(|why| Error::Refused(format!("Not saved: {why}")))
    }

    pub fn switch(&self, word: &str, repo: &str) -> Option<(bool, String)> {
        let (rest, repo) = match word.strip_prefix("repo-") {
            Some(rest) => (rest, Some(repo)),
            None => (word, None),
        };
        let (switch, on) = Switch::of_word(rest)?;
        Some(said(self.flip(switch, on, repo)))
    }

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

    fn whats_new(&self, on: Option<bool>) -> Result<String, Error> {
        let on = on.ok_or("on: true or false")?;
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
        ConfigFile::of(self.state_dir).edit(false, &self.by, |raw| {
            let Some(entry) = repos::find_mut(raw, name) else {
                return Err(Error::UnknownRepo(name.to_string()));
            };
            match (entry.as_object_mut(), on) {
                (Some(map), true) => map.remove("auto_review"),
                (Some(map), false) => map.insert("auto_review".into(), json!(false)),
                (None, _) => None,
            };
            Ok((true, ()))
        })?;
        Ok(format!(
            "{} {} for {name}",
            switch.name,
            if on { "on" } else { "off" }
        ))
    }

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

    fn parse_repo(input: &str) -> Option<(Option<&str>, &str)> {
        if pattern::REPO.fits(input) {
            return Some((None, input));
        }
        let (host, slug) = input.split_once('/')?;
        (pattern::HOST.fits(host)
            && (host.contains('.') || host.contains(':'))
            && pattern::REPO.fits(slug))
        .then_some((Some(host), slug))
    }

    pub fn add_repo(&self, repo: &str) -> Result<String, Error> {
        let trimmed = repo.trim();
        let Some((given_host, slug)) = Self::parse_repo(trimmed) else {
            return Err(Error::Refused(
                "Name it as owner/name or host/owner/name.".into(),
            ));
        };
        ConfigFile::of(self.state_dir).edit(true, &self.by, |raw| {
            let default_host = repos::default_host(raw);
            let target_host = given_host
                .map(str::to_lowercase)
                .filter(|host| !host.eq_ignore_ascii_case(&default_host));
            let effective_host = target_host.as_deref().unwrap_or(&default_host);
            let wanted = repos::RepoKey::of(effective_host, slug);
            let mut entries = raw["repos"].as_array().cloned().unwrap_or_default();
            if entries
                .iter()
                .any(|entry| repos::RepoKey::of_entry(entry, raw).as_ref() == Some(&wanted))
            {
                return Ok((false, format!("{trimmed} is watched already")));
            }
            let names: Vec<String> = entries.iter().map(repos::shown_name).collect();
            let fitting = Self::fitting_name(&repos::short_of(slug));
            if let Some(problem) =
                Rows::repo_problem(slug, &fitting, target_host.as_deref().unwrap_or(""), &names)
            {
                return Err(Error::Refused(problem));
            }
            let mut entry = json!({"repo": slug});
            if let Some(host) = &target_host {
                entry["host"] = json!(host);
            }
            if fitting != repos::short_of(slug) {
                entry["name"] = json!(fitting);
            }
            entries.push(entry);
            ConfigFile::put(raw, &["repos"], json!(entries));
            Ok((true, format!("{trimmed} added")))
        })
    }

    pub fn hours_said(&self, said: &Hours<'_>) -> Result<String, Error> {
        match *said {
            Hours::On => self.put_hours("", "", Some(true)),
            Hours::Off => self.put_hours("", "", Some(false)),
            Hours::Window { from, to } => self.put_hours(from, to, Some(true)),
        }
    }

    pub fn put_hours(&self, from: &str, to: &str, on: Option<bool>) -> Result<String, Error> {
        let time = |given: &str, kept: String| {
            if given.trim().is_empty() {
                Ok(kept)
            } else {
                pattern::hhmm(given).ok_or(Error::Refused(
                    "a time of day, 24 h (HH:MM, e.g. 08:00)".into(),
                ))
            }
        };
        let (on, from, to) = ConfigFile::of(self.state_dir).edit(false, &self.by, |raw| {
            let saved = WorkingHours::of(raw);
            let (from, to) = (time(from, saved.from)?, time(to, saved.to)?);
            let on = on.unwrap_or(saved.on);
            ConfigFile::put(
                raw,
                &["working_hours"],
                json!({"on": on, "from": from, "to": to}),
            );
            Ok((true, (on, from, to)))
        })?;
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

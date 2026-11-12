//! What the page's buttons say to POST /api/action about Settings: a check interval, the working hours, What's new and
//! a repo's Automatic review switch, and the switches by their ids. A button comes typed, with its own fields
//! (prw-core's `SettingsButton`). Each answers `(ok, message)`.

use prw_core::action::SettingsButton;
use prw_core::statedir::StateDir;
use serde_json::json;

use crate::fields::{broken, field, whole};
use crate::file::read_raw;
use crate::{set, switches};

/// 60 -> "1 min", 3600 -> "1 h", 0 -> "manual".
pub fn interval_text(seconds: i64) -> String {
    match seconds {
        0 => "manual".into(),
        n if n % 3600 == 0 => format!("{} h", n / 3600),
        n if n % 60 == 0 => format!("{} min", n / 60),
        n => format!("{n} s"),
    }
}

fn need_config(state_dir: &StateDir) -> Result<(), String> {
    match read_raw(state_dir)? {
        Some(_) => Ok(()),
        None => Err("no config.json yet: run the setup first".into()),
    }
}

/// A header preset or the panel's duration: `check_interval`, or with `after` the after-hours one.
fn interval(state_dir: &StateDir, after: bool, seconds: Option<i64>) -> Result<String, String> {
    let key = if after {
        "after_hours_interval"
    } else {
        "check_interval"
    };
    let rule = field(key).ok_or("which interval?")?;
    let Some(seconds) = seconds.filter(|n| broken(rule, &json!(n)).is_none()) else {
        return Err(rule.rule.into());
    };
    need_config(state_dir)?;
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
    let saved = read_raw(state_dir)?.unwrap_or_default();
    if saved.get(key).and_then(whole) == Some(seconds) {
        return Ok(said);
    }
    set::key(state_dir, &[key], json!(seconds), &set::by("interval"))?;
    Ok(said)
}

/// What's new's "Don't show this after updates" and Settings' switch: `update_show_whats_new`.
fn whats_new(state_dir: &StateDir, on: Option<bool>) -> Result<String, String> {
    let on = on.ok_or("on: true or false")?;
    need_config(state_dir)?;
    set::key(
        state_dir,
        &["update_show_whats_new"],
        json!(on),
        &set::by("What's new"),
    )?;
    Ok(if on {
        "What's new opens after an update"
    } else {
        "after an update: a short note, not What's new"
    }
    .into())
}

/// One press of Settings on the page (POST /api/action): the state folder, and who pressed, for the settings'
/// history.
pub struct Press<'a> {
    pub state_dir: &'a StateDir,
    pub by: String,
}

impl Press<'_> {
    /// A button that is no switch.
    pub fn button(&self, button: SettingsButton) -> (bool, String) {
        said(match button {
            SettingsButton::Interval { after, seconds } => interval(self.state_dir, after, seconds),
            SettingsButton::Hours { from, to, on } => self.hours(from, to, on),
            SettingsButton::WhatsNew { on } => whats_new(self.state_dir, on),
        })
    }

    /// The working hours' picker and switch: a time left out (empty) keeps the saved one, and so does `on` left out.
    fn hours(&self, from: &str, to: &str, on: Option<bool>) -> Result<String, String> {
        need_config(self.state_dir)?;
        switches::put_hours(self.state_dir, (from, to), on, &self.by)
            .map_err(|why| format!("Not saved: {why}"))
    }

    /// A switch by its word, `<id>-on`, `<id>-off` or `repo-<id>-on|off` on `repo`: None when the word names no
    /// switch.
    pub fn switch(&self, word: &str, repo: &str) -> Option<(bool, String)> {
        let (rest, repo) = match word.strip_prefix("repo-") {
            Some(rest) => (rest, Some(repo)),
            None => (word, None),
        };
        let (switch, on) = switches::of_word(rest)?;
        Some(said(switches::flip(
            self.state_dir,
            switch,
            on,
            repo,
            &self.by,
        )))
    }
}

fn said(result: Result<String, String>) -> (bool, String) {
    match result {
        Ok(message) => (true, message),
        Err(message) => (false, message),
    }
}

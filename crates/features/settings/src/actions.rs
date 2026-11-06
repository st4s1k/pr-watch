//! What the page's buttons say to POST /api/action about Settings: a check interval, the working hours, What's new and
//! a repo's Automatic review switch, and the switches by their ids. Each answers `(ok, message)`.
use std::path::Path;

use serde_json::{json, Value};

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

fn need_config(state_dir: &Path) -> Result<(), String> {
    match read_raw(state_dir)? {
        Some(_) => Ok(()),
        None => Err("no config.json yet: run the setup first".into()),
    }
}

/// A header preset or the panel's duration: `check_interval`, or with `after` the after-hours one.
fn interval(state_dir: &Path, request: &Value) -> Result<String, String> {
    let key = if request["after"] == json!(true) {
        "after_hours_interval"
    } else {
        "check_interval"
    };
    let rule = field(key).ok_or("which interval?")?;
    let seconds = request["seconds"]
        .as_i64()
        .filter(|_| request["seconds"].is_i64());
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
    if saved.get(key).and_then(whole_of) == Some(seconds) {
        return Ok(said);
    }
    set::key(state_dir, &[key], json!(seconds), &set::by("interval"))?;
    Ok(said)
}

fn whole_of(value: &Value) -> Option<i64> {
    whole(value)
}

/// The working hours' picker and switch: `from`, `to` (a time left out keeps the saved one) and `on` (left out keeps it).
fn hours(state_dir: &Path, request: &Value, who: &str) -> Result<String, String> {
    need_config(state_dir)?;
    let time = |end: &str| request[end].as_str().unwrap_or_default();
    switches::put_hours(
        state_dir,
        (time("from"), time("to")),
        request["on"].as_bool(),
        who,
    )
    .map_err(|why| format!("Not saved: {why}"))
}

/// What's new's "Don't show this after updates" and Settings' switch: `update_show_whats_new`.
fn whats_new(state_dir: &Path, request: &Value) -> Result<String, String> {
    let on = request["on"].as_bool().ok_or("on: true or false")?;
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

/// The words of POST /api/action this file answers: None when `word` is not one of them.
pub fn run(state_dir: &Path, word: &str, request: &Value) -> Option<(bool, String)> {
    let by = request["by"]
        .as_str()
        .map_or_else(|| set::by(word), String::from);
    let said = match word {
        "interval" => interval(state_dir, request),
        "hours" => hours(state_dir, request, &by),
        "whats-new" => whats_new(state_dir, request),
        _ => {
            let (id, on, repo) = if let Some(rest) = word.strip_prefix("repo-") {
                let (switch, on) = switches::of_word(rest)?;
                (switch, on, Some(request["repo"].as_str().unwrap_or("")))
            } else {
                let (switch, on) = switches::of_word(word)?;
                (switch, on, None)
            };
            switches::flip(state_dir, id, on, repo, &by)
        }
    };
    Some(match said {
        Ok(message) => (true, message),
        Err(message) => (false, message),
    })
}

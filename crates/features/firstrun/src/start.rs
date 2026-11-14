//! Start watching: config.json through Settings' own checks (your GitHub host and login, the ticked repos and Automatic
//! review, every other key as it was or at its default), the review skills when Automatic review is on, and what the
//! first check said.
use crate::Error;
use prw_core::statedir::StateDir;
use std::fs;

use prw_install::skills;
use prw_settings::file::ConfigFile;
use prw_settings::preset::Preset;
use prw_settings::{github, validate};
use serde_json::{json, Value};

/// What Start watching is asked.
pub struct Ask<'a> {
    pub host: &'a str,
    pub repos: &'a [String],
    pub review: bool,
    /// The team preset used on screen 2, whole.
    pub preset: Option<&'a Value>,
}

/// The config that would be saved: what is there (a re-run) or nothing, with the host, the login, the ticked repos and
/// the switch. A ticked repo keeps its own settings; an unticked one goes.
fn compose(old: Option<Value>, ask: &Ask, me: &str) -> Value {
    let mut raw = old.filter(Value::is_object).unwrap_or_else(|| json!({}));
    let before: Vec<Value> = raw["repos"].as_array().cloned().unwrap_or_default();
    raw["github_host"] = json!(ask.host);
    raw["me"] = json!(me);
    raw["repos"] = ask
        .repos
        .iter()
        .map(|repo| {
            before
                .iter()
                .find(|entry| entry["repo"] == json!(repo))
                .cloned()
                .unwrap_or_else(|| json!({"repo": repo}))
        })
        .collect();
    if !raw["auto_review"].is_object() {
        raw["auto_review"] = json!({});
    }
    raw["auto_review"]["on"] = json!(ask.review);
    raw
}

/// Save config.json (the version before kept as config.json.bak). Ok: one line per step done. Err: what is wrong, one
/// line each; nothing is written then.
pub fn save_config(state_dir: &StateDir, ask: &Ask) -> Result<Vec<String>, Vec<String>> {
    let me = github::login_of(ask.host)
        .map_err(|why| vec![format!("gh is not signed in to {} ({why})", ask.host)])?;
    let old = ConfigFile::of(state_dir)
        .read_raw()
        .map_err(|why| vec![why.to_string()])?;
    let mut raw = compose(old, ask, &me);
    if let Some(preset) = ask.preset {
        raw = Preset(preset).apply(&raw).0;
    }
    let (errors, clean) = validate(&raw, true);
    if !errors.is_empty() {
        return Err(errors
            .iter()
            .map(|(_, why)| why.as_str().unwrap_or("not valid").to_string())
            .collect());
    }
    ConfigFile::of(state_dir)
        .save(&clean, true, "the first run")
        .map_err(|why| vec![why.to_string()])?;
    let config = state_dir.config();
    let backup = config.with_extension("json.bak");
    if !backup.exists() {
        // a first run has no version before: the backup starts as the first one
        let _ = fs::copy(&config, &backup);
    }
    Ok(vec![
        "Settings saved".to_string(),
        format!("GitHub login OK ({me})"),
        "Repos readable".to_string(),
    ])
}

/// The review skills, as `prw install --skills` installs them.
pub fn install_skills(state_dir: &StateDir) -> Result<String, Error> {
    let ask = skills::Ask {
        force: false,
        dry: false,
        review: true,
        extras: &[],
    };
    skills::install(state_dir, &ask)?;
    Ok("Review skills installed".into())
}

/// The first check as the check's steps kept it: Ok is "First check OK: 3 repos, 7 open PRs", Err what failed, with the
/// repo named (`said` is what the check itself answered when it did not run).
pub fn checked(steps: &Value, said: &str) -> Result<String, Error> {
    let read = &steps["steps"][0];
    if read["state"] == "done" {
        let summary = read["summary"]
            .as_str()
            .unwrap_or("")
            .replace("PRs", "open PRs");
        return Ok(format!("First check OK: {summary}"));
    }
    let lines: Vec<&str> = read["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|line| line["text"].as_str())
        .collect();
    Err(Error::FirstCheck(if lines.is_empty() {
        said.to_string()
    } else {
        lines.join("; ")
    }))
}

/// What a run again starts from: the saved repos and the saved switch.
pub struct Saved {
    pub repos: Vec<String>,
    pub review: Option<bool>,
}

pub fn saved(state_dir: &StateDir) -> Option<Saved> {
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

//! `prw install` and `prw uninstall` (and the first run's and Settings' switches that do the same): config.json when
//! there is none, the review skills as your copy, the ticket-workflow skill and the ticket board when asked, and the
//! waiting-PRs hook in Claude's settings. A second install changes nothing; `--dry-run` writes nothing.
pub mod board;
pub mod check;
mod config;
pub mod extras;
pub mod hook;
pub mod howto;
pub mod merge;
pub mod release;
pub mod rules;
pub mod skills;
pub mod uninstall;

use prw_core::config::Settings;
use std::fs;

use prw_core::programs;
use prw_core::statedir::StateDir;
use serde_json::json;

/// What `prw install` is asked to do.
#[derive(Default)]
pub struct Install<'a> {
    pub dry: bool,
    /// `--skills`: the review skills; `--force` replaces a folder of your own.
    pub skills: bool,
    pub force: bool,
    pub ticket_workflow: bool,
    pub ticket_board: bool,
    pub no_ticket_board: bool,
    pub session_list: bool,
    /// For a first config.json.
    pub host: &'a str,
    pub repos: &'a [&'a str],
}

/// Run the system's installer for a missing tool.
pub fn fix(tool: &str) -> Result<String, String> {
    programs::install(tool)
}

fn need(found: Option<std::path::PathBuf>, what: &str, fix: &str) -> Result<(), String> {
    found
        .map(|_| ())
        .ok_or_else(|| format!("{what} not found; install it: {fix}"))
}

/// The steps of an install, one line each; Err is the reason it stopped.
pub fn run(state_dir: &StateDir, ask: &Install) -> Result<Vec<String>, String> {
    need(
        programs::find("gh"),
        "GitHub CLI",
        &programs::fix("gh").text(),
    )?;
    let mut lines = Vec::new();
    if !ask.dry {
        fs::create_dir_all(state_dir)
            .map_err(|why| format!("{} is not made: {why}", state_dir.display()))?;
    }
    if state_dir.config().is_file() {
        lines.push(format!("config: {}", state_dir.config().display()));
    } else if ask.dry {
        lines.push(
            "no config yet: a real run reads your GitHub login and writes config.json".into(),
        );
    } else {
        let host = if ask.host.is_empty() {
            "github.com"
        } else {
            ask.host
        };
        lines.push(config::first(state_dir, host, ask.repos)?);
    }
    if ask.session_list && !ask.dry {
        Settings::put(state_dir, &["session_list"], json!(true))?;
    }
    let extras: Vec<&str> = if ask.ticket_workflow || ask.ticket_board {
        skills::OPTIONAL.to_vec()
    } else {
        Vec::new()
    };
    if ask.skills || !extras.is_empty() {
        let wanted = skills::Ask {
            force: ask.force,
            dry: ask.dry,
            review: ask.skills,
            extras: &extras,
        };
        lines.extend(skills::install(state_dir, &wanted)?);
    }
    if ask.ticket_board || ask.no_ticket_board {
        let step = if ask.no_ticket_board {
            board::remove(ask.dry)
        } else {
            board::install(ask.dry)
        };
        lines.push(step.unwrap_or_else(|why| why));
    }
    let on = ask.session_list || Settings::of(state_dir).setting("session_list") == json!(true);
    match hook::change(state_dir, !on, ask.dry) {
        Ok(done) => {
            lines.push(format!("waiting-PRs hook: {}", done.status));
            if let Some(backup) = done.backup {
                lines.push(format!("  the settings before: {}", backup.display()));
            }
        }
        Err(why) => lines.push(format!("the waiting-PRs hook was not changed: {why}")),
    }
    Ok(lines)
}

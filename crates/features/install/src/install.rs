//! What `prw install` does, one step per line.
use prw_core::config::Settings;
use std::fs;

use prw_core::programs;
use prw_core::statedir::StateDir;
use serde_json::json;

use crate::board::Board;
use crate::config::Config;
use crate::hook::Hook;
use crate::skills::{Ask, Skills, OPTIONAL};
use crate::Error;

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

impl Install<'_> {
    /// Run the system's installer for a missing tool.
    pub fn fix(tool: &str) -> Result<String, Error> {
        Ok(programs::install(tool)?)
    }

    fn need(found: Option<std::path::PathBuf>, what: &str, fix: &str) -> Result<(), Error> {
        found.map(|_| ()).ok_or_else(|| Error::Missing {
            what: what.into(),
            fix: fix.into(),
        })
    }

    /// The steps of an install, one line each; Err is the reason it stopped.
    pub fn run(&self, state_dir: &StateDir) -> Result<Vec<String>, Error> {
        Install::need(
            programs::find("gh"),
            "GitHub CLI",
            &programs::fix("gh").text(),
        )?;
        let mut lines = Vec::new();
        if !self.dry {
            fs::create_dir_all(state_dir).map_err(|why| Error::NotMade {
                path: state_dir.to_path_buf(),
                why,
            })?;
        }
        if state_dir.config().is_file() {
            lines.push(format!("config: {}", state_dir.config().display()));
        } else if self.dry {
            lines.push(
                "no config yet: a real run reads your GitHub login and writes config.json".into(),
            );
        } else {
            let host = if self.host.is_empty() {
                "github.com"
            } else {
                self.host
            };
            lines.push(Config::new(state_dir).first(host, self.repos)?);
        }
        if self.session_list && !self.dry {
            Settings::put(state_dir, &["session_list"], json!(true))?;
        }
        let extras: Vec<&str> = if self.ticket_workflow || self.ticket_board {
            OPTIONAL.to_vec()
        } else {
            Vec::new()
        };
        if self.skills || !extras.is_empty() {
            let wanted = Ask {
                force: self.force,
                dry: self.dry,
                review: self.skills,
                extras: &extras,
            };
            lines.extend(Skills::new(state_dir).install(&wanted)?);
        }
        if self.ticket_board || self.no_ticket_board {
            let step = if self.no_ticket_board {
                Board::remove(self.dry)
            } else {
                Board::install(self.dry)
            };
            lines.push(step.unwrap_or_else(|why| why.to_string()));
        }
        let on =
            self.session_list || Settings::of(state_dir).setting("session_list") == json!(true);
        match Hook::new(state_dir).change(!on, self.dry) {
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
}

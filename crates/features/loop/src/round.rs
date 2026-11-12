//! One check, from the look at GitHub to the steps and the events: the blocking work the loop runs on its own thread.

use prw_core::statedir::StateDir;
use prw_core::{clock, log, process};
use prw_errors::Report;
use prw_pr::check::Check;

use crate::net::{self, Place};
use crate::{events, steps};

/// What a check came to.
pub struct Outcome {
    /// What it did, for Check now: "nothing new", or what changed.
    pub said: String,
    /// A place could not be reached: nothing was checked.
    pub paused: Option<Place>,
    pub ok: bool,
}

impl Outcome {
    pub fn failed(said: String) -> Outcome {
        Outcome {
            said,
            paused: None,
            ok: false,
        }
    }
}

/// A check's failure, one record in Errors (about `repo` when it is one repo's).
pub fn reported(state_dir: &StateDir, repo: Option<&str>, why: &str) {
    let mut error = Report::new("watcher", "error", why);
    error.repo = repo.map(String::from);
    error.fix_hint = Some("It is tried again at the next check.".into());
    prw_errors::report(state_dir, &error);
}

/// One round of the loop: `checker` checks unless a place is out of reach, and what it found is told.
pub fn run(state_dir: &StateDir, checker: &dyn Check) -> Outcome {
    if let Some(place) = net::waiting_for(state_dir) {
        checker.offline();
        return Outcome {
            said: place.text(),
            paused: Some(place),
            ok: false,
        };
    }
    steps::begin(state_dir, clock::now());
    let report = checker
        .check(&mut |progress| steps::progressed(state_dir, progress))
        .map_err(|failure| failure.line);
    match report {
        // stopped at its limit: the loop has said so, this one is only the unwinding
        Err(why) if process::is_halted() => {
            steps::failed(state_dir, &why, clock::now());
            Outcome::failed(why)
        }
        Err(why) => {
            log::action(&format!("check: failed: {why}"));
            reported(state_dir, None, &why);
            steps::failed(state_dir, &why, clock::now());
            Outcome::failed(why)
        }
        Ok(report) => {
            for (repo, why) in &report.failed {
                reported(state_dir, Some(repo), why);
            }
            if report.failed.is_empty() {
                prw_errors::recovered(state_dir, "watcher");
            }
            prw_errors::announce_recovered(state_dir);
            let found = events::of(&report);
            events::tell(state_dir, &found);
            events::tell_main(state_dir, &report.main);
            steps::finish(state_dir, &report, &found, clock::now());
            let told = |lines: Vec<&str>| lines.join("; ");
            let (said, ok) = if !report.failed.is_empty() {
                (
                    told(report.failed.iter().map(|(_, why)| why.as_str()).collect()),
                    false,
                )
            } else if found.is_empty() {
                ("nothing new".to_string(), true)
            } else {
                (
                    told(found.iter().map(|event| event.text.as_str()).collect()),
                    true,
                )
            };
            Outcome {
                said,
                paused: None,
                ok,
            }
        }
    }
}

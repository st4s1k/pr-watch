//! One check, from the look at GitHub to the steps and the events: the blocking work the loop runs on its own thread.
use std::path::Path;

use prw_core::table::Registry;
use prw_core::{clock, log, paths, store};

use crate::{events, net, steps};

/// The pause's one line.
pub const PAUSED: &str = "paused: can't reach GitHub";

/// What a check came to.
pub struct Outcome {
    /// What it did, for Check now: "nothing new", or what changed.
    pub said: String,
    /// GitHub could not be reached: nothing was checked.
    pub paused: bool,
    pub ok: bool,
}

impl Outcome {
    pub fn failed(said: String) -> Outcome {
        Outcome {
            said,
            paused: false,
            ok: false,
        }
    }
}

pub fn run(state_dir: &Path, registry: &Registry) -> Outcome {
    if net::unreachable(state_dir) {
        return Outcome {
            said: PAUSED.into(),
            paused: true,
            ok: false,
        };
    }
    steps::begin(state_dir, clock::now());
    let report = store::open(&paths::db(state_dir))
        .map_err(|why| why.to_string())
        .and_then(|mut conn| {
            prw_check::once(state_dir, registry, &mut conn, clock::now())
                .map_err(|failure| failure.line)
        });
    match report {
        Err(why) => {
            log::action(&format!("check: failed: {why}"));
            steps::failed(state_dir, &why, clock::now());
            Outcome::failed(why)
        }
        Ok(report) => {
            let found = events::of(&report);
            events::tell(state_dir, &found);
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
                paused: false,
                ok,
            }
        }
    }
}

use super::clock::Clock;
use super::state::WatchState;
use crate::cmds::devhome::DevHome;
use crate::reader::sources::Step;
use crate::reader::when::When;
use crate::session::pool::KeyRest;
use crate::session::probe::Probe;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const NOTE: &str = ".claude-check";
const EVERY: i64 = 30 * 60;
const CONFIRM_AFTER: i64 = 5 * 60;
const IN_A_ROW: i64 = 60 * 60;

pub trait ClaudeSource {
    fn probe(&self) -> Probe;
    fn refused(&self) -> bool;
    fn rest(&self, until: i64);
    fn answered(&self) -> bool;
}

pub struct RealClaudeSource {
    state: PathBuf,
}

impl RealClaudeSource {
    pub fn at(tools: &Path) -> Self {
        Self {
            state: DevHome::of(tools).join("state"),
        }
    }
}

impl ClaudeSource for RealClaudeSource {
    fn probe(&self) -> Probe {
        Probe::claude()
    }

    fn refused(&self) -> bool {
        KeyRest::is_there(&self.state, Step::Subscription)
    }

    fn rest(&self, until: i64) {
        KeyRest::rest(
            &self.state,
            Step::Subscription,
            until,
            KeyRest::PLAN_WHY,
            Timestamp::now(),
        );
    }

    fn answered(&self) -> bool {
        KeyRest::clear(&self.state, Step::Subscription)
    }
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
struct Note {
    next: i64,
    refused_at: Option<i64>,
}

pub struct ClaudeCheck;

impl ClaudeCheck {
    pub fn look(clock: &dyn Clock, state: &dyn WatchState, claude: &dyn ClaudeSource) {
        let kept: Note = serde_json::from_str(&state.read(NOTE)).unwrap_or_default();
        if clock.seconds() < kept.next {
            return;
        }
        let probe = claude.probe();
        let now = clock.seconds();
        let note = match probe {
            Probe::Answered => {
                if claude.answered() {
                    state.say("watchdog: Claude answers again: sessions use its subscription");
                }
                Note {
                    next: now + EVERY,
                    refused_at: None,
                }
            }
            Probe::Refused => Self::refused(state, claude, kept, now),
            Probe::Unclear => Note {
                next: now + EVERY,
                ..kept
            },
        };
        state.write(NOTE, &serde_json::json!(note).to_string());
    }

    fn refused(state: &dyn WatchState, claude: &dyn ClaudeSource, kept: Note, now: i64) -> Note {
        let known = claude.refused();
        if !known && kept.refused_at.is_none_or(|at| now - at > IN_A_ROW) {
            return Note {
                next: now + CONFIRM_AFTER,
                refused_at: Some(now),
            };
        }
        let until = now + KeyRest::CLAUDE_REST;
        claude.rest(until);
        if !known {
            let at = Timestamp::from_second(now).unwrap_or_default();
            let back = When::back(until, at, &TimeZone::system(), "").unwrap_or_default();
            state.say(&format!(
                "watchdog: Claude refused two calls in a row for the plan or the sign-in: its subscription rests until {back}"
            ));
        }
        Note {
            next: now + EVERY,
            refused_at: None,
        }
    }
}

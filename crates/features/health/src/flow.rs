//! The flow rule `late`, read from the move log: a key whose last move put it in a state that has a limit, and that
//! stayed there past the limit, within the day. (A refused move did not happen.) A wait of yours that lasts past a
//! day is no longer in the log, so the kept states are the second source (`Late::is_long_wait`).
use prw_core::config::Settings;
use std::collections::HashMap;

use prw_core::statedir::StateDir;
use prw_core::table::Registry;
use prw_core::{clock, door, store, uncounted};
use prw_pr::engine::PR;
use prw_pr::late::Late;
use prw_sessions::judge::Judge;

use crate::problem::{since_words, Problem};

/// Moves are looked at for a day.
pub(crate) const DAY: i64 = 24 * 3600;

/// While checks are Manual, only Check now moves a key on, whatever its state.
const MANUAL_FIX: &str = "Checks are Manual: press Check now in the header.";

/// The line of a state whose limit reads again: the check reads the key again once at its limit, so no check moves it on
/// after that.
macro_rules! read_again {
    ($rest:literal) => {
        concat!("The check read it again at its limit, once. ", $rest)
    };
}

/// What moves a key on from a state that has a limit: one line for each, read from the rows that leave it.
fn state_fix(table: &str, state: &str) -> Option<&'static str> {
    Some(match (table, state) {
        ("pr", "in_review") => read_again!("The review has not answered. Open the card."),
        ("pr", "fixing") => read_again!(
            "If your own session holds the ticket, answer on the card, or wait for that session."
        ),
        ("pr", "pushing") => read_again!("The push has not ended. Open the card to see why."),
        ("pr", "behind_main") => {
            read_again!("The rebase has not run. Open the card to see what holds it.")
        }
        ("pr", "conflicts_with_main") => {
            read_again!("The conflict session has not solved it. Open the card.")
        }
        ("pr", "check_failing") => {
            read_again!("Its check still fails and no fix is read. Open the card.")
        }
        ("pr", "reworking") => {
            read_again!("The rework session has not staged its fixes. Open the card.")
        }
        ("pr", "merging") => read_again!("The merge has not ended. Open the card."),
        ("pr", "your_call") => "It waits for your call. Open the card and decide.",
        ("pr", "staged") => "Its fixes wait for you. Open the card, push or drop them.",
        ("pr", "merge_refused") => "GitHub refused the merge twice. Open the card to see why.",
        ("item", "asked") => {
            read_again!("No review pass has read the finding. Open the card.")
        }
        ("item", "debating") => {
            read_again!("The review has not read your session's answer. Open the card.")
        }
        ("pass", "running") => {
            "Press Check now. The review ends when it is done, or the app ends it as hung."
        }
        ("pass", "paused") => {
            read_again!("It waits for a free worker, or for you. Open the card.")
        }
        ("session", "starting") => {
            "Press Check now. The session starts working, or the app ends it as stalled."
        }
        ("session", "idle") => {
            "Press Check now. A prompt wakes the idle session, or the app ends it."
        }
        ("step", "read") => {
            read_again!("The plan session has not begun its plan. Open the ticket.")
        }
        ("step", "plan") => {
            read_again!("The plan session has not written the plan. Open the ticket.")
        }
        ("step", "build") => {
            read_again!("The build session has not moved it to Testing. Open the ticket.")
        }
        ("step", "test") => {
            read_again!("The build session has not opened the PR. Open the ticket.")
        }
        ("step", "finishing") => {
            "Press Check now. The build session delivers the ticket, or the check ends it as Over."
        }
        ("step", "moving_jira") => {
            "Press Check now. The check moves the ticket in Jira, or the row says what it waits for."
        }
        _ => return None,
    })
}

/// `45 min`, `2 h`, `2 h 5 min`.
fn spent(minutes: i64) -> String {
    match (minutes / 60, minutes % 60) {
        (0, _) => format!("{minutes} min"),
        (hours, 0) => format!("{hours} h"),
        (hours, rest) => format!("{hours} h {rest} min"),
    }
}

/// The probe of the late moves: the state folder and the tables' limits.
pub(crate) struct Flow<'a> {
    pub(crate) state_dir: &'a StateDir,
    pub(crate) registry: &'a Registry,
}

impl Flow<'_> {
    /// `, parked 15:00 UTC` for a key whose park flag is set; the time is left out for a park that did not keep it.
    fn parked_words(conn: &store::Connection, table: &str, key: &str) -> String {
        match door::Kept::read(conn, table, key) {
            Ok(Some(kept)) if kept.parked && kept.parked_at > 0 => {
                format!(", parked {}", since_words(kept.parked_at))
            }
            Ok(Some(kept)) if kept.parked => ", parked".into(),
            _ => String::new(),
        }
    }

    /// `. The watch looked 3 times in 12 hours: an app bug, for the triage` for a key the watch looked at as often as
    /// it may.
    fn watched_words(conn: &store::Connection, key: &str, now: i64) -> String {
        if Judge::spent(conn, key, now) {
            format!(
                ". The watch looked {}: an app bug, for the triage",
                Judge::limit_words()
            )
        } else {
            String::new()
        }
    }

    pub(crate) fn late(&self) -> Vec<Problem> {
        let (state_dir, registry) = (self.state_dir, self.registry);
        let Ok(conn) = store::open(&state_dir.db()) else {
            return Vec::new();
        };
        let now = clock::now();
        let moves = door::MoveRow::since(&conn, now - DAY).unwrap_or_default();
        let last: HashMap<(&str, &str), _> = moves
            .iter()
            .filter(|one| !one.refused)
            .map(|one| ((one.tbl.as_str(), one.key.as_str()), one))
            .collect();
        let kept = door::KeyState::list(&conn, registry, Some(PR)).unwrap_or_default();
        let held = kept
            .iter()
            .filter(|one| Late::is_long_wait(&one.state))
            .map(|one| {
                (
                    one.tbl.as_str(),
                    one.key.as_str(),
                    one.state.as_str(),
                    one.since.as_str(),
                )
            });
        let settings = Settings::of(state_dir);
        let manual = settings.setting("check_interval").as_u64() == Some(0);
        let late = Late::of(&conn, settings.auto_fix());
        let mut found: Vec<Problem> = last
            .values()
            .map(|one| {
                (
                    one.tbl.as_str(),
                    one.key.as_str(),
                    one.to.as_str(),
                    one.at.as_str(),
                )
            })
            .chain(held)
            .filter_map(|(tbl, key, to, since)| {
                let state = *registry.table(tbl)?.state(to)?;
                let at = clock::parse(since)?;
                let state = late.state(tbl, key, at, state, &settings, now).ok()??;
                let limit = state
                    .minutes(&settings)
                    .map_or(String::new(), |minutes| format!(", limit {minutes} min"));
                let problem = Problem::new(
                    &format!("late:{tbl}:{key}"),
                    format!("{tbl} {key} in {}", state.word),
                )
                .since(
                    at,
                    &format!(
                        "{}{limit}, owner {}{}{}",
                        spent(uncounted::awake(at, now) / 60),
                        state.owner.word(),
                        Self::parked_words(&conn, tbl, key),
                        Self::watched_words(&conn, key, now)
                    ),
                );
                Some(
                    match manual.then_some(MANUAL_FIX).or_else(|| state_fix(tbl, to)) {
                        Some(fix) => problem.with_fix(fix),
                        None => problem,
                    },
                )
            })
            .collect();
        found.sort_by(|a, b| a.id.cmp(&b.id));
        found
    }
}

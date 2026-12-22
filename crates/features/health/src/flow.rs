use prw_core::config::Settings;
use prw_core::parkedexit::ParkedExit;
use prw_core::table::{Owner, StateDef, TableDef};
use std::collections::HashSet;

use prw_pr::late::{Late, STEP};
use prw_sessions::judge::Judge;
use prw_store::registry::Registry;
use prw_store::{door, store};
use prw_types::statedir::StateDir;
use prw_types::{clock, uncounted};

use crate::problem::{since_words, Error, Problem};

pub(crate) const DAY: i64 = 24 * 3600;

const MANUAL_FIX: &str = "Checks are Manual: press Check now in the header.";

macro_rules! parked {
    ($way_out:literal) => {
        concat!("It is parked and waits for you. ", $way_out)
    };
}

fn parked_fix(exit: ParkedExit) -> &'static str {
    match exit {
        ParkedExit::Stop => {
            parked!("Open the ticket: Stop clears the park, then Resume goes on from its plan.")
        }
        ParkedExit::ByHand => parked!("Do the part by hand, then close the ticket in Jira."),
        ParkedExit::Yours => parked!("Open the ticket: its card says what to do."),
        ParkedExit::NextMove => {
            "It is parked. It goes on by itself at its next move: a PR that opens or ends, a subtask that is done, or Done in Jira."
        }
    }
}

macro_rules! read_again {
    ($rest:literal) => {
        concat!("The check read it again at its limit, once. ", $rest)
    };
}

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
        ("say", "sending") => {
            "Press Check now. A post has not ended: the app reads GitHub before it posts again."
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
        ("step", "local") => {
            "Press Check now. The local work session does the part by hand, or the watch looks at it at its limit."
        }
        ("step", "your_call") => {
            "It waits for your call. Open the ticket: Jira cannot make its move."
        }
        ("step", "moving_jira") => {
            "Press Check now. The check moves the ticket in Jira, or the row says what it waits for."
        }
        _ => return None,
    })
}

pub(crate) struct Flow<'a> {
    pub(crate) state_dir: &'a StateDir,
    pub(crate) registry: &'a Registry,
}

impl Flow<'_> {
    fn parked_words(parked: bool, parked_at: i64) -> String {
        match (parked, parked_at > 0) {
            (true, true) => format!(", parked {}", since_words(parked_at)),
            (true, false) => ", parked".into(),
            (false, _) => String::new(),
        }
    }

    fn watched_words(conn: &store::Db, key: &str, now: i64) -> String {
        if Judge::spent(conn, key, now) {
            format!(
                ". The watch looked {}: an app bug, for the triage",
                Judge::limit_words()
            )
        } else {
            String::new()
        }
    }

    fn late_id(row: &door::StateRow) -> String {
        format!("late:{}:{}", row.tbl, row.key)
    }

    fn parked_step(
        conn: &store::Db,
        row: &door::StateRow,
        table: &TableDef,
        state: StateDef,
        since: i64,
        now: i64,
    ) -> Option<Problem> {
        Late::passed_long_wait(since, now).then(|| {
            Problem::new(
                &Self::late_id(row),
                format!("{} {} in {}, parked", row.tbl, row.key, state.word),
            )
            .since(
                since,
                &format!(
                    "{}, owner {}{}",
                    clock::span(uncounted::awake(since, now)),
                    Owner::You.word(),
                    Self::watched_words(conn, &row.key, now)
                ),
            )
            .with_fix(parked_fix(ParkedExit::of(table, state.id)))
        })
    }

    pub(crate) fn late(&self) -> Result<Vec<Problem>, Error> {
        let (state_dir, registry) = (self.state_dir, self.registry);
        let conn = store::open(&state_dir.db())?;
        let now = clock::now();
        let rows = door::StateRow::list(&conn)?;
        let settings = Settings::of(state_dir);
        let watched: HashSet<String> = settings
            .watched()
            .into_iter()
            .map(|repo| repo.name.to_string())
            .collect();
        let manual = settings.setting("check_interval").as_u64() == Some(0);
        let late = Late::of(&conn, settings.auto_fix());
        let mut found: Vec<Problem> = rows
            .iter()
            .filter_map(|row| {
                if row
                    .key
                    .split_once('#')
                    .is_some_and(|(repo, _)| !watched.contains(repo))
                {
                    return None;
                }
                let table = registry.table(&row.tbl)?;
                let state = *table.state(&row.state)?;
                if state.end {
                    return None;
                }
                if let Some(since) = row.parked_since().filter(|_| row.tbl == STEP) {
                    return Self::parked_step(&conn, row, table, state, since, now);
                }
                let state = late
                    .state(&row.tbl, &row.key, row.since, state, &settings, now)
                    .ok()??;
                let limit = state
                    .minutes(&settings)
                    .map_or(String::new(), |minutes| format!(", limit {minutes} min"));
                let problem = Problem::new(
                    &Self::late_id(row),
                    format!("{} {} in {}", row.tbl, row.key, state.word),
                )
                .since(
                    row.since,
                    &format!(
                        "{}{limit}, owner {}{}{}",
                        clock::span(uncounted::awake(row.since, now)),
                        state.owner.word(),
                        Self::parked_words(row.parked, row.parked_at),
                        Self::watched_words(&conn, &row.key, now)
                    ),
                );
                Some(
                    match manual
                        .then_some(MANUAL_FIX)
                        .or_else(|| state_fix(&row.tbl, &row.state))
                    {
                        Some(fix) => problem.with_fix(fix),
                        None => problem,
                    },
                )
            })
            .collect();
        found.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(found)
    }
}

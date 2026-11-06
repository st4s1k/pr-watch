//! A ticket's step, moved by the check. Each check sends every ticket its whole picture (its PRs' kept states, Jira's
//! status, its subtasks), and the step table picks the move: the last PR merged is finishing, every PR closed is over,
//! Jira Done with no PR open is done, a reassignment is Not yours, and a subtask that waited for a sibling goes to plan
//! once the sibling is done or over. A ticket's session stays open while its PR is open; moving to finishing tells it
//! to finish (a session that ended is taken up again with its memory), and `stay.rs` ends it once the merge is old
//! enough. Nothing here writes to Jira or GitHub.
use std::collections::HashMap;
use std::path::Path;

use prw_core::door::{self, Call, Moved};
use prw_core::log;
use prw_core::store::Connection;
use prw_core::table::{Owner, Registry};
use prw_sessions::record;
use prw_sessions::record::Record;
use serde_json::Value;

use crate::prs::{self, Pr};
use crate::{claims, read, work};

pub const TABLE: &str = "step";
const BY: &str = "check";
/// The steps a reassignment can interrupt.
const WORKING: [&str; 7] = ["read", "plan", "waits", "plan_ready", "build", "test", "pr"];
/// The steps after the last PR step, where the PRs decide.
const AFTER_PR: [&str; 3] = ["pr", "finishing", "over"];
/// The steps that end a subtask's turn: its sibling may start.
const ENDED: [&str; 2] = ["done", "over"];

/// What a ticket's picture holds for its step.
pub struct Facts<'a> {
    pub mine: bool,
    /// Jira says Done.
    pub done: bool,
    pub prs: &'a [Pr],
    /// The sibling a subtask waits for, if one is not done or over yet.
    pub blocker: Option<&'a str>,
    /// You claimed the ticket or its story: PR Watch takes it on again only when you let go.
    pub claimed: bool,
    /// What shows that someone, not PR Watch, is on the ticket (`work::found`); read only where it decides.
    pub on_it: Option<String>,
}

/// The move the picture asks of the step table in `step`: (event, why), or none.
pub fn event<'a>(step: &str, facts: &'a Facts) -> Option<(&'static str, &'a str)> {
    let ended = !facts.prs.is_empty() && facts.prs.iter().all(|pr| !pr.open());
    if facts.done && step != "done" && !AFTER_PR.contains(&step) {
        return Some(("all_merged", "Jira says Done"));
    }
    if AFTER_PR.contains(&step) && ended {
        if facts.done {
            return Some(("all_merged", "Jira says Done and no PR is open"));
        }
        let merged = facts.prs.iter().any(|pr| pr.merged);
        match (step, merged) {
            ("pr", true) => return Some(("merged", "its last PR merged")),
            ("pr", false) => return Some(("pr_closed", "its last PR closed")),
            _ => {}
        }
    }
    match step {
        _ if !facts.mine && WORKING.contains(&step) => {
            Some(("reassigned", "it is not yours in Jira any more"))
        }
        "not_yours" if facts.mine && !facts.claimed && facts.on_it.is_none() => {
            Some(("back_on_it", "it is yours in Jira again"))
        }
        "waits" if facts.blocker.is_none() && !facts.claimed => Some(match &facts.on_it {
            Some(line) => ("on_it", line.as_str()),
            None => ("sibling_done", "its sibling is done or over"),
        }),
        _ => None,
    }
}

/// {ticket: (step, version)} for the rows given.
pub fn steps_of(conn: &Connection, rows: &[&Value]) -> HashMap<String, (String, i64)> {
    rows.iter()
        .filter_map(|row| row["key"].as_str())
        .filter_map(|key| {
            let kept = door::read(conn, TABLE, key).ok().flatten()?;
            (!kept.state.is_empty()).then(|| (key.to_string(), (kept.state, kept.version)))
        })
        .collect()
}

/// The key of the sibling `key` waits for: the first before it in Jira's rank, under the same story, yours, that is
/// neither Done in Jira nor done or over in its step.
pub fn blocker<'a>(
    rows: &[&'a Value],
    steps: &HashMap<String, (String, i64)>,
    key: &str,
) -> Option<&'a str> {
    let parent = rows.iter().find(|row| row["key"] == key)?["parent"]["key"].as_str()?;
    rows.iter()
        .take_while(|row| row["key"] != key)
        .filter(|row| row["parent"]["key"] == parent && row["mine"] == true)
        .find(|row| {
            let kept = steps.get(row["key"].as_str().unwrap_or(""));
            !read::done(row) && !kept.is_some_and(|(step, _)| ENDED.contains(&step.as_str()))
        })
        .and_then(|row| row["key"].as_str())
}

/// The plan and build sessions alive now, of any ticket.
fn is_work(one: &Record) -> bool {
    one.kind == "build" || one.kind == "plan"
}

pub fn live_sessions_of(conn: &Connection, key: &str) -> Vec<Record> {
    record::live(conn)
        .unwrap_or_default()
        .into_iter()
        .filter(|one| one.key == key && is_work(one))
        .collect()
}

/// The ticket keys (a subtask's too) a plan or build session is alive on.
pub fn live_keys(conn: &Connection) -> Vec<String> {
    record::live(conn)
        .unwrap_or_default()
        .into_iter()
        .filter(is_work)
        .map(|one| one.key)
        .collect()
}

/// `event` on `key`'s step by `by`, the job of the state it leads to named for the door.
pub fn move_step(
    conn: &mut Connection,
    reg: &Registry,
    (key, event, why): (&str, &str, &str),
    by: &str,
    now: i64,
) -> Result<Moved, String> {
    // the job of the state the event leads to: asked of the table before the move
    let from = door::read(conn, TABLE, key)
        .ok()
        .flatten()
        .map(|kept| kept.state);
    let job_kind = reg.table(TABLE).and_then(|table| {
        let to = table
            .next_from(from.as_deref()?)
            .find(|row| row.event == event)?
            .to;
        match table.state(to)?.owner {
            Owner::Session(kind) => Some(kind),
            Owner::You | Owner::App | Owner::Github | Owner::Nobody => None,
        }
    });
    let call = Call {
        tbl: TABLE,
        key,
        event,
        by,
        version: None,
        why: Some(why),
        job_kind,
    };
    let moved = door::move_key(conn, reg, &call, now).map_err(|failure| failure.line)?;
    if event == "build_it" {
        crate::mirror::built(conn, key, by, now);
    }
    Ok(moved)
}

/// One pass over the rows: each ticket with a kept step is sent its picture. `siblings` picks the moves of the
/// waiting subtasks, which read the steps the first pass left.
fn pass(
    conn: &mut Connection,
    reg: &Registry,
    state_dir: &Path,
    rows: &[&Value],
    siblings: bool,
    now: i64,
) -> Vec<String> {
    let steps = steps_of(conn, rows);
    let prs = prs::by_ticket(conn);
    let mut lines = Vec::new();
    for row in rows {
        let key = row["key"].as_str().unwrap_or("");
        let Some((step, _)) = steps.get(key) else {
            continue;
        };
        let mut facts = Facts {
            mine: row["mine"] == true,
            done: read::done(row),
            prs: prs.get(key).map_or(&[], Vec::as_slice),
            blocker: blocker(rows, &steps, key),
            claimed: claims::held(conn, key).is_some(),
            on_it: None,
        };
        let free = match step.as_str() {
            "waits" => facts.blocker.is_none(),
            "not_yours" => true,
            _ => false,
        };
        if free && facts.mine && !facts.claimed && !facts.done {
            match work::found(state_dir, conn, key) {
                Ok(found) => facts.on_it = found,
                Err(why) => {
                    lines.push(format!("{key}: stays where it is: {why}"));
                    continue;
                }
            }
        }
        let Some((event, why)) =
            event(step, &facts).filter(|(event, _)| (*event == "sibling_done") == siblings)
        else {
            continue;
        };
        match move_step(conn, reg, (key, event, why), BY, now) {
            Ok(Moved::Moved { from, to, .. }) => {
                let line = format!("{key}: {from} → {to}: {why}");
                log::action(&line);
                lines.push(line);
                match to.as_str() {
                    "finishing" => lines.extend(crate::finish::tell(conn, state_dir, key)),
                    "plan" => lines.push(
                        work::begin_plan(state_dir, conn, row)
                            .unwrap_or_else(|why| format!("{key}: its plan did not start: {why}")),
                    ),
                    _ => {}
                }
            }
            Ok(Moved::Same { .. }) => {}
            Err(why) => lines.push(format!("{key}: {why}")),
        }
    }
    lines
}

/// The check's turn: every ticket of the read is sent its picture, then the sessions of the merged tickets that
/// stayed open long enough end.
pub fn follow(
    state_dir: &Path,
    reg: &Registry,
    conn: &mut Connection,
    data: &Value,
    now: i64,
) -> Vec<String> {
    let rows = read::all(data);
    let mut lines = pass(conn, reg, state_dir, &rows, false, now);
    lines.extend(pass(conn, reg, state_dir, &rows, true, now));
    lines.extend(crate::stay::run(conn, state_dir, &rows, now));
    lines.extend(crate::autofix::switches(conn, state_dir));
    lines.extend(crate::cleanup::run(conn, state_dir, &rows));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pr(merged: bool, closed: bool) -> Pr {
        Pr {
            repo: "orders".into(),
            number: "1".into(),
            merged,
            closed,
        }
    }

    fn facts<'a>(prs: &'a [Pr], done: bool) -> Facts<'a> {
        Facts {
            mine: true,
            done,
            prs,
            blocker: None,
            claimed: false,
            on_it: None,
        }
    }

    #[test]
    fn the_prs_decide_the_step_after_pr() {
        let (open, merged, closed) = (pr(false, false), pr(true, true), pr(false, true));
        assert_eq!(
            event("pr", &facts(std::slice::from_ref(&merged), false))
                .unwrap()
                .0,
            "merged"
        );
        assert_eq!(
            event("pr", &facts(std::slice::from_ref(&closed), false))
                .unwrap()
                .0,
            "pr_closed"
        );
        assert_eq!(
            event("pr", &facts(&[merged.clone(), open.clone()], false)),
            None
        );
        assert_eq!(
            event("pr", &facts(&[closed], true)).unwrap().0,
            "all_merged"
        );
        assert_eq!(
            event("pr", &facts(&[open], true)),
            None,
            "an open PR is not over"
        );
        assert_eq!(
            event("finishing", &facts(&[merged], false)),
            None,
            "the session finishes it"
        );
        assert_eq!(event("pr", &facts(&[], true)), None, "no PR to read");
        assert_eq!(event("plan", &facts(&[], true)).unwrap().0, "all_merged");
        assert_eq!(event("done", &facts(&[], true)), None, "done stays");
    }

    #[test]
    fn a_waiting_subtask_goes_on_when_nothing_blocks_it() {
        let mut waiting = facts(&[], false);
        assert_eq!(event("waits", &waiting).unwrap().0, "sibling_done");
        waiting.blocker = Some("ABC-2");
        assert_eq!(event("waits", &waiting), None);
    }

    #[test]
    fn a_waiting_subtask_with_someone_on_it_is_not_yours() {
        let mut waiting = facts(&[], false);
        waiting.on_it = Some("ABC-1: on it by hand: orders #138".into());
        assert_eq!(
            event("waits", &waiting),
            Some(("on_it", "ABC-1: on it by hand: orders #138"))
        );
        assert_eq!(event("not_yours", &waiting), None, "and stays there");
    }

    #[test]
    fn a_claim_holds_a_ticket_and_its_waiting_subtasks_where_they_are() {
        let mut claimed = facts(&[], false);
        claimed.claimed = true;
        assert_eq!(event("not_yours", &claimed), None);
        assert_eq!(event("waits", &claimed), None);
    }

    #[test]
    fn a_ticket_that_is_not_yours_is_left_and_taken_back() {
        let mut theirs = facts(&[], false);
        theirs.mine = false;
        assert_eq!(event("build", &theirs).unwrap().0, "reassigned");
        assert_eq!(event("done", &theirs), None);
        assert_eq!(
            event("not_yours", &facts(&[], false)).unwrap().0,
            "back_on_it"
        );
    }
}

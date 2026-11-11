//! Your claims on tickets: you are on a ticket, so PR Watch keeps off it. A claim is kept as a note (`ticket-claim`,
//! {by, at}, plus `own`: the reason, when a session handed the ticket back as your own task with `prw own`); it moves the ticket (and, for a story, its subtasks) at work to Not yours, ends their sessions, makes the
//! session's `step`, `ask` and `question` exit 3, and holds the check back from taking the ticket on again. Letting go
//! brings the tickets back to plan, in the conversation they had, or, with a PR of yours on them, to PR open, where
//! PR Watch looks after the PR again and starts no plan.
use std::path::Path;

use prw_core::door::Moved;
use prw_core::store::Connection;
use prw_core::table::{Registry, Who};
use prw_core::{claimed, clock, keep};
use serde_json::json;

use crate::event::StepEvent;
use crate::ticket::Ticket;
use crate::{prs, read, work};

const BY: Who = Who::You;

/// A Jira key: letters, a dash, digits.
pub fn is_key(key: &str) -> bool {
    key.split_once('-').is_some_and(|(project, number)| {
        project.starts_with(|first: char| first.is_ascii_uppercase())
            && project
                .chars()
                .all(|one| one.is_ascii_uppercase() || one.is_ascii_digit())
            && !number.is_empty()
            && number.chars().all(|one| one.is_ascii_digit())
    })
}

/// The claim that holds `key` (its own, or its story's), as a line saying whose it is; none when nobody is on it.
pub fn held(conn: &Connection, key: &str) -> Option<String> {
    claimed::held(conn, key)
}

/// `key` and the subtasks of it that are yours: what a claim on it reaches.
fn reach(conn: &Connection, key: &str) -> Vec<String> {
    let data = read::kept(conn);
    let mut keys = vec![key.to_string()];
    keys.extend(
        read::all(&data)
            .into_iter()
            .filter(|row| row["parent"]["key"] == key && row["mine"] == true)
            .filter_map(|row| row["key"].as_str().map(String::from)),
    );
    keys
}

/// You are on `key` (`by`: who ran it): the first claim stays.
pub fn claim(
    state_dir: &Path,
    reg: &Registry,
    conn: &mut Connection,
    (key, by): (&str, &str),
    now: i64,
) -> Result<String, String> {
    keep_claim(state_dir, reg, conn, (key, by), None, now)
}

/// A session hands `key`, a subtask or a lone ticket with nothing to code, back as your own task: a claim marked with
/// `why`. A story is refused: a claim on a story reaches its subtasks.
pub fn own(
    state_dir: &Path,
    reg: &Registry,
    conn: &mut Connection,
    (key, by, why): (&str, &str, &str),
    now: i64,
) -> Result<String, String> {
    if !is_key(key) {
        return Err(format!("{key} is no Jira key"));
    }
    if why.trim().is_empty() {
        return Err("own needs the reason: prw own <KEY> \"<why>\"".into());
    }
    let data = read::kept(conn);
    if read::all(&data)
        .iter()
        .any(|row| row["parent"]["key"] == key)
    {
        return Err("own takes a subtask or a lone ticket".into());
    }
    let said = keep_claim(state_dir, reg, conn, (key, by), Some(why), now)?;
    Ok(if said.contains("claimed already") {
        said
    } else {
        format!("{key}: your own task. PR Watch starts nothing on it; this session ends now.")
    })
}

/// The reason of the own task kept on `key` itself; none for a plain claim or no claim.
pub fn own_task(conn: &Connection, key: &str) -> Option<String> {
    claimed::kept(conn, key)?["own"].as_str().map(String::from)
}

fn keep_claim(
    state_dir: &Path,
    reg: &Registry,
    conn: &mut Connection,
    (key, by): (&str, &str),
    own: Option<&str>,
    now: i64,
) -> Result<String, String> {
    if !is_key(key) {
        return Err(format!("{key} is no Jira key"));
    }
    if let Some(before) = claimed::kept(conn, key) {
        return Ok(format!(
            "{key}: claimed already, by {} since {}.",
            before["by"].as_str().unwrap_or(""),
            before["at"].as_str().unwrap_or("")
        ));
    }
    let mut note = json!({"by": by, "at": clock::stamp(now)});
    if let Some(why) = own {
        note["own"] = json!(why);
    }
    keep::note_put(conn, claimed::NOTE, key, &note.to_string()).map_err(|failure| failure.line)?;
    let reached = reach(conn, key);
    let rows = read::kept(conn);
    let rows = read::all(&rows);
    let steps = Ticket::with_steps(conn, &rows);
    for ticket in reached.iter().filter_map(|one| steps.get(one)) {
        // a step that has no way to Not yours (done, over, stopped) stays as it is
        let why = match own {
            Some(why) => format!("{key} is your own task: {why}"),
            None => format!("you claimed {key}"),
        };
        if let Ok(Moved::Moved { .. }) =
            ticket.advance((conn, reg), (StepEvent::Claimed, &why), BY, now)
        {
            for session in ticket.sessions(conn) {
                let _ = prw_sessions::end::close(conn, state_dir, &session);
            }
        }
    }
    Ok(format!(
        "{key}: claimed. PR Watch starts nothing on it; its own session on it stops before its next step."
    ))
}

/// You give `key` back: its tickets at Not yours with no PR of yours are back in plan, their sessions going on; one with
/// a PR of yours goes to PR open and starts no plan. A teammate's PR or a branch on origin refuses.
pub fn unclaim(
    state_dir: &Path,
    reg: &Registry,
    conn: &mut Connection,
    key: &str,
    now: i64,
) -> Result<String, String> {
    if !is_key(key) {
        return Err(format!("{key} is no Jira key"));
    }
    if claimed::kept(conn, key).is_none() {
        return Ok(format!("{key}: nobody claimed it."));
    }
    let data = read::kept(conn);
    let rows = read::all(&data);
    let steps = Ticket::with_steps(conn, &rows);
    let at_not_yours = |one: &str| {
        steps
            .get(one)
            .is_some_and(|ticket| ticket.id() == "not_yours")
    };
    for one in reach(conn, key) {
        if at_not_yours(&one) {
            if let Some(line) = work::found(state_dir, conn, &one, false)? {
                return Err(line);
            }
        }
    }
    keep::note_del(conn, claimed::NOTE, key).map_err(|failure| failure.line)?;
    let mut kept_prs = Vec::new();
    for one in reach(conn, key) {
        let row = rows
            .iter()
            .find(|row| row["key"] == one.as_str() && row["mine"] == true);
        let (Some(row), Some(ticket), true) = (
            row,
            steps.get(&one),
            at_not_yours(&one) && held(conn, &one).is_none(),
        ) else {
            continue;
        };
        if let Some(pr) = prs::by_ticket(conn)
            .get(&one)
            .and_then(|list| prs::shown(list))
        {
            let why = format!("you gave {key} back");
            if let Ok(Moved::Moved { .. }) =
                ticket.advance((conn, reg), (StepEvent::PrOpened, &why), BY, now)
            {
                kept_prs.push(format!("#{}", pr.number));
            }
            continue;
        }
        let why = format!("you let {key} go");
        if let Ok(Moved::Moved { .. }) =
            ticket.advance((conn, reg), (StepEvent::BackOnIt, &why), BY, now)
        {
            let _ = work::begin_plan(state_dir, conn, row);
        }
    }
    if !kept_prs.is_empty() {
        return Ok(format!(
            "{key}: given back. PR Watch looks after {}.",
            kept_prs.join(", ")
        ));
    }
    Ok(format!("{key}: let go. PR Watch may start on it again."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jira_key_is_letters_a_dash_and_digits() {
        assert!(is_key("ABC-5121"));
        assert!(is_key("A1-2"));
        assert!(!is_key("abc-1"));
        assert!(!is_key("ABC-"));
        assert!(!is_key("ABC1"));
        assert!(!is_key("nonsense"));
    }
}

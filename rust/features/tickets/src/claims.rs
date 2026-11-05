//! Your claims on tickets: you are on a ticket, so PR Watch keeps off it. A claim is kept as a note (`ticket-claim`,
//! {by, at}); it moves the ticket (and, for a story, its subtasks) at work to Not yours, ends their sessions, makes the
//! session's `step`, `ask` and `question` exit 3, and holds the check back from taking the ticket on again. Letting go
//! brings the tickets back to plan, in the conversation they had.
use std::path::Path;

use prw_core::door::Moved;
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_core::{clock, keep};
use serde_json::{json, Value};

use crate::flow::{live_sessions_of, move_step, steps_of};
use crate::{read, work};

const NOTE: &str = "ticket-claim";
const BY: &str = "you";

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

fn kept(conn: &Connection, key: &str) -> Option<Value> {
    serde_json::from_str(&keep::note_get(conn, NOTE, key).ok().flatten()?).ok()
}

/// The claim that holds `key` (its own, or its story's), as a line saying whose it is; none when nobody is on it.
pub fn held(conn: &Connection, key: &str) -> Option<String> {
    let data = read::kept(conn);
    let story = read::all(&data)
        .into_iter()
        .find(|row| row["key"] == key)
        .and_then(|row| row["parent"]["key"].as_str().map(String::from));
    [Some(key.to_string()), story]
        .into_iter()
        .flatten()
        .find_map(|claimed| {
            let claim = kept(conn, &claimed)?;
            Some(format!(
                "{claimed} is claimed by {} since {}: PR Watch's session stops here",
                claim["by"].as_str().unwrap_or("a terminal"),
                claim["at"].as_str().unwrap_or("")
            ))
        })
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
    if !is_key(key) {
        return Err(format!("{key} is no Jira key"));
    }
    if let Some(before) = kept(conn, key) {
        return Ok(format!(
            "{key}: claimed already, by {} since {}.",
            before["by"].as_str().unwrap_or(""),
            before["at"].as_str().unwrap_or("")
        ));
    }
    keep::note_put(
        conn,
        NOTE,
        key,
        &json!({"by": by, "at": clock::stamp(now)}).to_string(),
    )
    .map_err(|failure| failure.line)?;
    let reached = reach(conn, key);
    let rows = read::kept(conn);
    let rows = read::all(&rows);
    let steps = steps_of(conn, &rows);
    for one in reached.iter().filter(|one| steps.contains_key(*one)) {
        // a step that has no way to Not yours (done, over, stopped) stays as it is
        let why = format!("you claimed {key}");
        if let Ok(Moved::Moved { .. }) = move_step(conn, reg, (one, "claimed", &why), BY, now) {
            for session in live_sessions_of(conn, one) {
                let _ = prw_sessions::end::close(conn, state_dir, &session);
            }
        }
    }
    Ok(format!(
        "{key}: claimed. PR Watch starts nothing on it; its own session on it stops before its next step."
    ))
}

/// You let `key` go: its tickets at Not yours are back in plan, their sessions going on.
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
    if kept(conn, key).is_none() {
        return Ok(format!("{key}: nobody claimed it."));
    }
    let data = read::kept(conn);
    let rows = read::all(&data);
    let steps = steps_of(conn, &rows);
    for one in reach(conn, key) {
        if steps.get(&one).is_some_and(|(step, _)| step == "not_yours") {
            if let Some(line) = work::found(state_dir, conn, &one)? {
                return Err(line);
            }
        }
    }
    keep::note_del(conn, NOTE, key).map_err(|failure| failure.line)?;
    for one in reach(conn, key) {
        let at_not_yours = steps.get(&one).is_some_and(|(step, _)| step == "not_yours");
        let row = rows
            .iter()
            .find(|row| row["key"] == one.as_str() && row["mine"] == true);
        let (Some(row), true) = (row, at_not_yours && held(conn, &one).is_none()) else {
            continue;
        };
        let why = format!("you let {key} go");
        if let Ok(Moved::Moved { .. }) = move_step(conn, reg, (&one, "back_on_it", &why), BY, now) {
            let _ = work::begin_plan(state_dir, conn, row);
        }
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

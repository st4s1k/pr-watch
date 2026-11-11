//! A state that waits for you reminds you once: a ticket's Plan ready, Stopped, Not yours and Asks you, a PR's Waits for
//! GitHub, Your call, Held and Merge refused, and its Fixing while its Auto-fix is off. At each check the state's stamp decides: it waited the setting's hours
//! (Settings › Tickets › Remind after, `tickets.remind_hours`, 4 by default, 1 to 168), this stay was not reminded
//! yet, and the notice is allowed now (the Notifications switch, the working hours); the stay is then kept as reminded.
//! A state left before the hours never reminds, a later stay is a new one, and a notice held back is tried at the next
//! check. A teammate's PR you moved to Quiet by hand (Held) never reminds. A stay long past its hour is let go, so a state kept for months does not speak. No timer: the stamps are the
//! clock.
use prw_core::door;
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_core::{clock, keep, log, notify, settings};
use prw_pr::picture::Picture;
use serde_json::{json, Value};

const KIND: &str = "reminded";
const DEFAULT_HOURS: i64 = 4;
const HOURS: (i64, i64) = (1, 168);
const STALE: i64 = 7 * clock::DAY;
/// Per table, the states that wait for you.
const WAITS: [(&str, &[&str]); 3] = [
    ("step", &["plan_ready", "stopped", "not_yours"]),
    ("question", &["asked"]),
    (
        "pr",
        &["waits_for_github", "your_call", "held", "merge_refused"],
    ),
];

/// The hours a state waits before it reminds: the setting, a value that is no number the default, one out of range
/// the nearest end.
pub fn hours(state_dir: &std::path::Path) -> i64 {
    settings::setting(state_dir, "tickets")["remind_hours"]
        .as_f64()
        .map_or(DEFAULT_HOURS, |given| {
            (given as i64).clamp(HOURS.0, HOURS.1)
        })
}

/// The whole hours a stay since `since` has waited when its reminder is due at `now` (waited `after` hours, not
/// reminded for this stay, not stale), else none.
pub fn due(since: i64, now: i64, after: i64, reminded: Option<i64>) -> Option<i64> {
    let waited = now - since;
    let late = waited < after * 3600 || waited > after * 3600 + STALE;
    (!late && reminded != Some(since)).then_some(waited / 3600)
}

fn slot(tbl: &str, key: &str) -> String {
    format!("{tbl} {key}")
}

/// The stay of `tbl`'s `key` that was reminded: its `since`, and when.
fn reminded(conn: &Connection, tbl: &str, key: &str) -> Option<(i64, i64)> {
    let text = keep::note_get(conn, KIND, &slot(tbl, key)).ok().flatten()?;
    let kept: Value = serde_json::from_str(&text).ok()?;
    Some((kept["since"].as_i64()?, kept["at"].as_i64()?))
}

/// What the state map says beside a state whose stay was reminded ("reminded 17:05", local time), else "".
pub fn said(conn: &Connection, tbl: &str, key: &str, since: i64) -> String {
    match reminded(conn, tbl, key) {
        Some((stay, at)) if stay == since => {
            let minutes = clock::local_minutes(at);
            format!("reminded {:02}:{:02}", minutes / 60, minutes % 60)
        }
        _ => String::new(),
    }
}

fn allowed(state_dir: &std::path::Path, now: i64) -> bool {
    settings::notifications_on(state_dir)
        && settings::within(
            settings::working_hours(state_dir),
            clock::local_minutes(now),
        )
}

/// The check's turn: each waiting state whose reminder is due is told once. Returns one line each.
pub fn run(
    state_dir: &std::path::Path,
    reg: &Registry,
    conn: &mut Connection,
    now: i64,
) -> Vec<String> {
    let after = hours(state_dir);
    let title = settings::setting(state_dir, "title");
    let title = title
        .as_str()
        .filter(|title| !title.is_empty())
        .unwrap_or("PR Watch");
    let kept = door::list(conn, reg, None).unwrap_or_default();
    let mut lines = Vec::new();
    for one in kept {
        let waits = WAITS
            .iter()
            .any(|(tbl, states)| *tbl == one.tbl && states.contains(&one.state.as_str()))
            || (one.tbl == "pr"
                && prw_pr::autofix::waits_on(
                    conn,
                    settings::auto_fix(state_dir),
                    (&one.key, &one.state, clock::parse(&one.since).unwrap_or(0)),
                )
                .is_some());
        let by_hand =
            one.tbl == "pr" && one.state == "held" && !Picture::is_mine_at(conn, &one.key);
        let Some(since) = clock::parse(&one.since).filter(|_| waits && !one.parked && !by_hand)
        else {
            continue;
        };
        let stay = reminded(conn, &one.tbl, &one.key).map(|(stay, _)| stay);
        let Some(waited) = due(since, now, after, stay) else {
            continue;
        };
        if !allowed(state_dir, now) {
            continue;
        }
        let card = if one.tbl == "pr" {
            one.key.replacen('#', "/", 1)
        } else {
            String::new()
        };
        notify::send(
            title,
            &format!("{} waits for you · {} for {waited} h.", one.key, one.word),
            &card,
        );
        let record = json!({"since": since, "at": now});
        let _ = keep::note_put(conn, KIND, &slot(&one.tbl, &one.key), &record.to_string());
        let line = format!(
            "{} {}: reminded in {} after {waited} h",
            one.tbl, one.key, one.state
        );
        log::action(&line);
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 3600;

    #[test]
    fn a_stay_reminds_once_after_its_hours_and_never_when_stale() {
        assert_eq!(due(0, 4 * HOUR - 1, 4, None), None, "not yet");
        assert_eq!(due(0, 4 * HOUR, 4, None), Some(4));
        assert_eq!(due(0, 5 * HOUR + 60, 4, None), Some(5), "whole hours");
        assert_eq!(due(0, 5 * HOUR, 4, Some(0)), None, "this stay was told");
        assert_eq!(
            due(100, 5 * HOUR + 100, 4, Some(0)),
            Some(5),
            "a later stay is a new one"
        );
        assert_eq!(
            due(0, 4 * HOUR + STALE + 1, 4, None),
            None,
            "a stay of months stays quiet"
        );
    }
}

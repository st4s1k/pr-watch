//! The PRs of a ticket PR Watch started get Auto-fix and Auto-push, once: the ticket's Fully automatic choice (on unless
//! Start's dialog or the card's switch said off) is the value they are first given; a switch you flipped is never set
//! again by a check. The card's switch sets both on the ticket's open PRs now and for the ones that come.
use prw_core::keep;
use prw_core::store::Connection;

use crate::prs;
use crate::work::work_of;

const NOTE: &str = "ticket-auto";
const NAMES: [&str; 2] = ["auto_fix", "auto_push"];

/// The ticket's choice: on unless it was set off.
pub fn chosen(conn: &Connection, key: &str) -> bool {
    keep::note_get(conn, NOTE, key).ok().flatten().as_deref() != Some("off")
}

/// The card's Fully automatic switch (or Start's dialog) on `key`: kept for its PRs to come, and set on its open PRs.
pub fn flip(conn: &mut Connection, key: &str, on: bool) -> Result<String, String> {
    if work_of(conn, key).is_none() {
        return Err(format!("no session of PR Watch's is on {key}"));
    }
    keep::note_put(conn, NOTE, key, if on { "on" } else { "off" })
        .map_err(|failure| failure.line)?;
    let open: Vec<String> = prs::by_ticket(conn)
        .get(key)
        .into_iter()
        .flatten()
        .filter(|pr| pr.open())
        .map(prs::Pr::key)
        .collect();
    for pr in &open {
        for name in NAMES {
            keep::put_switch(conn, pr, name, on).map_err(|failure| failure.line)?;
        }
    }
    Ok(format!(
        "{key}: Fully automatic {}; {} open PR(s) follow",
        if on { "on" } else { "off" },
        open.len()
    ))
}

/// The PRs of a ticket PR Watch started get the ticket's choice, once: a switch you flipped is never set again.
pub fn switches(conn: &mut Connection) -> Vec<String> {
    let mut lines = Vec::new();
    for (ticket, prs) in prs::by_ticket(conn) {
        if work_of(conn, &ticket).is_none() {
            continue;
        }
        let on = chosen(conn, &ticket);
        for pr in prs.iter().filter(|pr| pr.open()) {
            for name in NAMES {
                let unset = matches!(keep::switch(conn, &pr.key(), name), Ok(None));
                if unset && keep::put_switch(conn, &pr.key(), name, on).is_ok() {
                    lines.push(format!(
                        "{ticket}: {} {name} {}, as PR Watch started it",
                        pr.key(),
                        if on { "on" } else { "off" }
                    ));
                }
            }
        }
    }
    lines
}

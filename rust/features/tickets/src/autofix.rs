//! The PRs of a ticket PR Watch started get Auto-fix and Auto-push.
use prw_core::keep;
use prw_core::store::Connection;

use crate::prs;
use crate::work::work_of;

/// The PRs of a ticket PR Watch started get Auto-fix and Auto-push, once: a switch you flipped is never set again.
pub fn switches(conn: &mut Connection) -> Vec<String> {
    let mut lines = Vec::new();
    for (ticket, prs) in prs::by_ticket(conn) {
        if work_of(conn, &ticket).is_none() {
            continue;
        }
        for pr in prs.iter().filter(|pr| pr.open()) {
            for name in ["auto_fix", "auto_push"] {
                let unset = matches!(keep::switch(conn, &pr.key(), name), Ok(None));
                if unset && keep::put_switch(conn, &pr.key(), name, true).is_ok() {
                    lines.push(format!(
                        "{ticket}: {} {name} on, as PR Watch started it",
                        pr.key()
                    ));
                }
            }
        }
    }
    lines
}

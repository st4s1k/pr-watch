//! A repo whose read fails is one line in actions.log, said again at most every 30 minutes while it goes on with the
//! same words, and one line when it works again: not one line at every check for a night of 502s.
use prw_core::store::Connection;
use prw_core::{clock, keep};

/// The note of a failing read (key: the repo): `since|loggedAt|why`, as seconds.
const KIND: &str = keep::READ_FAILING;
/// A failure that goes on is said again after this long.
const REMIND: i64 = 30 * 60;

/// The note's three parts, if the repo's read failed at the last check.
fn kept(conn: &Connection, repo: &str) -> Option<(i64, i64, String)> {
    let text = keep::note_get(conn, KIND, repo).ok().flatten()?;
    let mut parts = text.splitn(3, '|');
    let (since, logged) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    Some((since, logged, parts.next()?.to_string()))
}

fn hour_minute(at: i64) -> String {
    clock::stamp(at)[11..16].to_string()
}

/// The line to write for `repo`'s read that failed with `why`, if it is to be said now.
pub fn failed(conn: &mut Connection, repo: &str, why: &str, now: i64) -> Option<String> {
    let _ = keep::note_put(conn, keep::READ_TRIED, repo, &now.to_string());
    let (since, said) = match kept(conn, repo) {
        Some((since, logged, old)) if old == why => {
            if now - logged < REMIND {
                return None;
            }
            (since, true)
        }
        _ => (now, false),
    };
    let _ = keep::note_put(conn, KIND, repo, &format!("{since}|{now}|{why}"));
    Some(if said {
        format!(
            "{repo} still failing since {} UTC: {why}",
            hour_minute(since)
        )
    } else {
        why.to_string()
    })
}

/// The line to write when `repo`'s read works after it failed.
pub fn worked(conn: &mut Connection, repo: &str) -> Option<String> {
    let (since, _, _) = kept(conn, repo)?;
    let _ = keep::note_del(conn, KIND, repo);
    let _ = keep::note_del(conn, keep::READ_TRIED, repo);
    Some(format!(
        "{repo} recovered (failing since {} UTC)",
        hour_minute(since)
    ))
}

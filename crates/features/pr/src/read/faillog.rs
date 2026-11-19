//! A repo whose read fails is one line in actions.log, said again at most every 30 minutes while it goes on with the
//! same words, and one line when it works again: not one line at every check for a night of 502s.
use prw_core::store::Connection;
use prw_core::{clock, keep};

/// The note of a failing read (key: the repo): `since|loggedAt|why`, as seconds.
const KIND: &str = keep::READ_FAILING;
/// A failure that goes on is said again after this long.
const REMIND: i64 = 30 * 60;

/// What the actions log says of one repo's failing read.
pub struct Faillog<'a> {
    repo: &'a str,
}

impl<'a> Faillog<'a> {
    pub fn of(repo: &'a str) -> Faillog<'a> {
        Faillog { repo }
    }

    /// The note's three parts, if the repo's read failed at the last check.
    fn kept(&self, conn: &Connection) -> Option<(i64, i64, String)> {
        let text = keep::Keep::on(conn)
            .note_get(KIND, self.repo)
            .ok()
            .flatten()?;
        let mut parts = text.splitn(3, '|');
        let (since, logged) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        Some((since, logged, parts.next()?.to_string()))
    }

    fn hour_minute(at: i64) -> String {
        clock::stamp(at)[11..16].to_string()
    }

    /// The line to write for the repo's read that failed with `why`, if it is to be said now.
    pub fn failed(&self, conn: &mut Connection, why: &str, now: i64) -> Option<String> {
        let repo = self.repo;
        let _ = keep::Keep::on(conn).note_put(keep::READ_TRIED, repo, &now.to_string());
        let (since, said) = match self.kept(conn) {
            Some((since, logged, old)) if old == why => {
                if now - logged < REMIND {
                    return None;
                }
                (since, true)
            }
            _ => (now, false),
        };
        let _ = keep::Keep::on(conn).note_put(KIND, repo, &format!("{since}|{now}|{why}"));
        Some(if said {
            format!(
                "{repo} still failing since {} UTC: {why}",
                Self::hour_minute(since)
            )
        } else {
            why.to_string()
        })
    }

    /// The line to write when the repo's read works after it failed.
    pub fn worked(&self, conn: &mut Connection) -> Option<String> {
        let repo = self.repo;
        let (since, _, _) = self.kept(conn)?;
        let _ = keep::Keep::on(conn).note_del(KIND, repo);
        let _ = keep::Keep::on(conn).note_del(keep::READ_TRIED, repo);
        Some(format!(
            "{repo} recovered (failing since {} UTC)",
            Self::hour_minute(since)
        ))
    }
}

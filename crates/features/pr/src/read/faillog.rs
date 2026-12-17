use prw_core::log::OrLog;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::clock;

const KIND: &str = keep::READ_FAILING;
const REMIND: i64 = 30 * 60;

pub struct Faillog<'a> {
    repo: &'a str,
}

impl<'a> Faillog<'a> {
    pub fn of(repo: &'a str) -> Faillog<'a> {
        Faillog { repo }
    }

    fn kept(&self, conn: &Db) -> Option<(i64, i64, String)> {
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

    pub fn failed(&self, conn: &mut Db, why: &str, now: i64) -> Option<(String, bool)> {
        let repo = self.repo;
        keep::Keep::on(conn)
            .note_put(keep::READ_TRIED, repo, &now.to_string())
            .or_log("read tried note");
        let (since, said) = match self.kept(conn) {
            Some((since, logged, old)) if old == why => {
                if now - logged < REMIND {
                    return None;
                }
                (since, true)
            }
            _ => (now, false),
        };
        keep::Keep::on(conn)
            .note_put(KIND, repo, &format!("{since}|{now}|{why}"))
            .or_log("read fail note");
        let line = if said {
            format!(
                "{repo} still failing since {} UTC: {why}",
                Self::hour_minute(since)
            )
        } else {
            why.to_string()
        };
        Some((line, said))
    }

    pub fn worked(&self, conn: &mut Db) -> Option<String> {
        let repo = self.repo;
        let (since, _, _) = self.kept(conn)?;
        keep::Keep::on(conn)
            .note_del(KIND, repo)
            .or_log("read fail note");
        keep::Keep::on(conn)
            .note_del(keep::READ_TRIED, repo)
            .or_log("read tried note");
        Some(format!(
            "{repo} recovered (failing since {} UTC)",
            Self::hour_minute(since)
        ))
    }
}

#[cfg(test)]
#[path = "tests/faillog.rs"]
mod tests;

use prw_store::keep;
use prw_store::store::Connection;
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

    pub fn failed(&self, conn: &mut Connection, why: &str, now: i64) -> Option<(String, bool)> {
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

#[cfg(test)]
#[path = "tests/faillog.rs"]
mod tests;

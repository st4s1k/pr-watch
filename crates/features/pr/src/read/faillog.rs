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

    fn kept(&self, conn: &Db) -> Option<keep::ReadFailing> {
        keep::Keep::on(conn).read_failing(self.repo).ok().flatten()
    }

    fn hour_minute(at: i64) -> String {
        clock::stamp(at)[11..16].to_string()
    }

    pub fn failed(
        &self,
        conn: &mut Db,
        why: &str,
        network: bool,
        now: i64,
    ) -> Option<(String, bool)> {
        let why = prw_core::redact::Redact(why).text();
        let repo = self.repo;
        keep::Keep::on(conn)
            .note_put(keep::READ_TRIED, repo, &now.to_string())
            .or_log("read tried note");
        let (since, logged, is_new_text) = match self.kept(conn) {
            Some(old) => (old.since, old.logged, old.why != why),
            None => (now, now, true),
        };
        let still = now - logged >= REMIND;
        let failing = keep::ReadFailing {
            since,
            logged: if still { now } else { logged },
            network,
            why: why.clone(),
        };
        keep::Keep::on(conn)
            .put_read_failing(repo, &failing)
            .or_log("read fail note");
        if still {
            let start = Self::hour_minute(since);
            let line = format!("{repo} still failing since {start} UTC: {why}");
            return Some((line, true));
        }
        is_new_text.then_some((why, false))
    }

    pub fn slow(&self, conn: &mut Db, why: &str, now: i64) -> Option<(String, bool)> {
        let prev: u32 = keep::Keep::on(conn)
            .note_get(keep::READ_SLOW, self.repo)
            .ok()
            .flatten()
            .and_then(|text| text.parse().ok())
            .unwrap_or(0);
        let misses = prev.saturating_add(1);
        keep::Keep::on(conn)
            .note_put(keep::READ_SLOW, self.repo, &misses.to_string())
            .or_log("read slow note");
        if misses < 2 {
            return None;
        }
        self.failed(conn, why, false, now)
    }

    pub fn clear_slow(&self, conn: &mut Db) {
        keep::Keep::on(conn)
            .note_del(keep::READ_SLOW, self.repo)
            .or_log("read slow note");
    }

    pub fn worked(&self, conn: &mut Db, now: i64) -> Option<String> {
        let repo = self.repo;
        keep::Keep::on(conn)
            .note_put(keep::READ_WELL, repo, &now.to_string())
            .or_log("read well note");
        self.clear_slow(conn);
        let failing = self.kept(conn)?;
        keep::Keep::on(conn)
            .note_del(KIND, repo)
            .or_log("read fail note");
        keep::Keep::on(conn)
            .note_del(keep::READ_TRIED, repo)
            .or_log("read tried note");
        Some(format!(
            "{repo} recovered (failing since {} UTC)",
            Self::hour_minute(failing.since)
        ))
    }
}

#[cfg(test)]
#[path = "tests/faillog.rs"]
mod tests;

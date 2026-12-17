use crate::keep::Keep;
use crate::store::Db;
use prw_core::log::OrLog;
use prw_core::login::LoginCache;
use prw_types::gitlogin::GitLogin;

const NAME: &str = "github_login";
const TIME: &str = "github_login_at";

pub struct LoginNote<'a> {
    conn: &'a Db,
}

impl<'a> LoginNote<'a> {
    pub fn on(conn: &'a Db) -> Self {
        Self { conn }
    }

    pub fn name(&self, host: &str) -> Option<GitLogin> {
        Keep::on(self.conn)
            .note_get(NAME, host)
            .ok()
            .flatten()?
            .trim()
            .parse()
            .ok()
    }

    pub fn time(&self, host: &str) -> Option<i64> {
        Keep::on(self.conn)
            .note_get(TIME, host)
            .ok()
            .flatten()?
            .parse()
            .ok()
    }

    pub fn fresh(&self, host: &str, now: i64) -> Option<(i64, GitLogin)> {
        let at = self.time(host).filter(|at| now - at < LoginCache::TTL)?;
        Some((at, self.name(host)?))
    }

    pub fn keep(&self, host: &str, login: &GitLogin, at: i64) {
        let notes = Keep::on(self.conn);
        notes
            .note_put(NAME, host, login.as_str())
            .or_log("login note");
        notes
            .note_put(TIME, host, &at.to_string())
            .or_log("login time note");
    }

    pub fn keep_name(&self, host: &str, login: &GitLogin) {
        Keep::on(self.conn)
            .note_put(NAME, host, login.as_str())
            .or_log("login note");
    }
}

#[cfg(test)]
#[path = "tests/loginnote.rs"]
mod tests;

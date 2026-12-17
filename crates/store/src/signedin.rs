use crate::loginnote::LoginNote;
use crate::store::Db;
use prw_core::githost::GitHost;
use prw_core::login::LoginCache;
use prw_types::settings::Repo;

pub struct SignedIn<'a> {
    pub conn: Option<&'a Db>,
    pub account: Option<&'a dyn GitHost>,
}

impl SignedIn<'_> {
    pub fn named(&self, mut repo: Repo, now: i64) -> Repo {
        if repo.me.is_some() {
            return repo;
        }
        let host = repo.host_or_default().to_string();
        let note = self.conn.map(LoginNote::on);
        if let Some(mem) = LoginCache::get(&host, now) {
            repo.me = Some(mem);
            return repo;
        }
        if let Some((_, kept)) = note.as_ref().and_then(|note| note.fresh(&host, now)) {
            repo.me = Some(kept);
            return repo;
        }
        if let Some(account) = self.account {
            if let Ok(login) = LoginCache::resolve(&host, account, now) {
                if let Some(note) = &note {
                    note.keep(&host, &login, now);
                }
                repo.me = Some(login);
            }
        }
        repo
    }
}

#[cfg(test)]
#[path = "tests/signedin.rs"]
mod tests;

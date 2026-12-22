use prw_reviews::SessionWords;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use crate::passkey::PassKey;

pub(crate) struct PassRead<'a, F> {
    pub(crate) state_dir: &'a StateDir,
    pub(crate) session: &'a str,
    pub(crate) open: F,
}

impl<F: Fn() -> Result<Db, Failure>> PassRead<'_, F> {
    pub(crate) fn head(&self, repo: &str, n: &str) -> Option<String> {
        let key = self.key(repo, n)?;
        let conn = self.open_db(repo, n)?;
        SessionWords::pass_head(&conn, &key, self.session, clock::now())
    }

    pub(crate) fn keep(&self, repo: &str, n: &str, words: Vec<u64>) {
        let Some(key) = self.key(repo, n) else {
            return;
        };
        let Some(mut conn) = self.open_db(repo, n) else {
            return;
        };
        if let Err(why) =
            SessionWords::pass_read(&mut conn, &key, self.session, clock::now(), words)
        {
            prw_core::log::action(&format!(
                "{repo}#{n}: what the pass read is not kept: {}",
                why.line
            ));
        }
    }

    fn key(&self, repo: &str, n: &str) -> Option<String> {
        let pr = PrKey::said(repo, n).ok()?;
        PassKey {
            state_dir: self.state_dir,
        }
        .of(&pr)
    }

    fn open_db(&self, repo: &str, n: &str) -> Option<Db> {
        match (self.open)() {
            Ok(conn) => Some(conn),
            Err(why) => {
                prw_core::log::action(&format!("{repo}#{n}: database did not open: {}", why.line));
                None
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/passread.rs"]
mod tests;

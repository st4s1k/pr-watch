use std::collections::BTreeSet;

use prw_pr::engine::PASS_MARK;
use prw_pr::picture::Mark;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;

use crate::claim::Claim;

const SHOWN: &str = "pass-words";

pub(crate) struct WordsRead<'a> {
    key: &'a str,
}

impl<'a> WordsRead<'a> {
    pub(crate) fn of(key: &'a str) -> Self {
        Self { key }
    }

    pub(crate) fn add(
        &self,
        conn: &mut Db,
        session: &str,
        now: i64,
        words: impl IntoIterator<Item = u64>,
    ) -> Result<(), Failure> {
        if Claim::held(conn, self.key, now)?.is_none_or(|claim| claim.session != session) {
            return Ok(());
        }
        let mut all = self.kept(conn)?;
        all.extend(words);
        let kept = serde_json::to_string(&all).unwrap_or_default();
        keep::Keep::on(conn).note_put(SHOWN, self.key, &kept)
    }

    pub(crate) fn forget(&self, conn: &mut Db) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(SHOWN, self.key)
    }

    pub(crate) fn onto_mark(&self, conn: &mut Db) -> Result<(), Failure> {
        let words = self.kept(conn)?;
        let Some(mut mark) = keep::Keep::on(conn)
            .note_get(PASS_MARK, self.key)?
            .and_then(|kept| serde_json::from_str::<Mark>(&kept).ok())
        else {
            return Ok(());
        };
        mark.read = words.into_iter().collect();
        let kept = serde_json::to_string(&mark).unwrap_or_default();
        keep::Keep::on(conn).note_put(PASS_MARK, self.key, &kept)?;
        self.forget(conn)
    }

    fn kept(&self, conn: &Db) -> Result<BTreeSet<u64>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(SHOWN, self.key)?
            .and_then(|kept| serde_json::from_str(&kept).ok())
            .unwrap_or_default())
    }
}

#[cfg(test)]
#[path = "tests/wordsread.rs"]
mod tests;

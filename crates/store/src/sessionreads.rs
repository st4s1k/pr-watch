use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut};

use crate::keep;
use crate::store::{self, Db};
use prw_core::log::OrLog;
use prw_types::failure::{usage, Failure};
use prw_types::statedir::StateDir;

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct Reads(BTreeMap<String, BTreeMap<String, String>>);

impl Deref for Reads {
    type Target = BTreeMap<String, BTreeMap<String, String>>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for Reads {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl IntoIterator for Reads {
    type Item = (String, BTreeMap<String, String>);
    type IntoIter = std::collections::btree_map::IntoIter<String, BTreeMap<String, String>>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a> IntoIterator for &'a Reads {
    type Item = (&'a String, &'a BTreeMap<String, String>);
    type IntoIter = std::collections::btree_map::Iter<'a, String, BTreeMap<String, String>>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

pub(crate) const SESSION_READS: &str = "refs-session";

pub struct SessionReads<'a> {
    state_dir: &'a StateDir,
}

impl<'a> SessionReads<'a> {
    pub fn of(state_dir: &'a StateDir) -> SessionReads<'a> {
        SessionReads { state_dir }
    }

    pub fn noted(&self, repo: &str, commit: &str, paths: &[String]) {
        let Ok(session) = std::env::var("PR_WATCH_BACKGROUND") else {
            return;
        };
        if session.is_empty() || repo.is_empty() || paths.is_empty() {
            return;
        }
        let Ok(conn) = store::open(&self.state_dir.db()) else {
            return;
        };
        Self::note_paths(&conn, &session, repo, commit, paths).or_log("session reads note");
    }

    fn note_paths(
        conn: &Db,
        session: &str,
        repo: &str,
        commit: &str,
        paths: &[String],
    ) -> Result<(), Failure> {
        conn.write(|tx| {
            let mut kept: Reads = keep::Keep::on(tx)
                .note_get(SESSION_READS, session)?
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default();
            let mine = kept.entry(repo.to_string()).or_default();
            for one in paths {
                mine.entry(one.clone())
                    .or_insert_with(|| commit.to_string());
            }
            let text = serde_json::to_string(&kept).map_err(usage)?;
            keep::put_note(tx, SESSION_READS, session, &text)
        })
    }

    pub fn reads_of(conn: &Db, session: &str) -> Reads {
        keep::Keep::on(conn)
            .note_get(SESSION_READS, session)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn forget_reads(conn: &mut Db, session: &str) {
        keep::Keep::on(conn)
            .note_del(SESSION_READS, session)
            .or_log("session reads note");
    }
}

#[cfg(test)]
#[path = "tests/sessionreads.rs"]
mod tests;

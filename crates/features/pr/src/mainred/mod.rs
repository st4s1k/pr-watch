mod ci;
mod reads;
mod turn;

pub use self::reads::{MainRead, Reads};

use prw_core::githost::GitHost;
use prw_core::log;
use prw_core::notify::Notice;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::settings::Repo;
use serde_json::Value;

use self::ci::Ci;
use self::turn::Turn;

pub const BRANCH: &str = "main";

const CI: &str = "main-ci";
const TURN: &str = "main-turn";

pub struct Main<'a> {
    repo: &'a str,
}

impl<'a> Main<'a> {
    pub fn of(repo: &'a str) -> Main<'a> {
        Main { repo }
    }

    fn note(&self, conn: &Db, kind: &str) -> Option<Value> {
        let text = keep::Keep::on(conn).note_get(kind, self.repo).ok()??;
        serde_json::from_str(&text).ok()
    }

    pub fn ci(&self, conn: &Db) -> Option<Value> {
        self.note(conn, CI)
    }

    pub fn red(&self, conn: &Db) -> Option<bool> {
        let state = self.ci(conn)?["state"].as_str()?.to_string();
        (state != "unknown").then_some(state == "red")
    }

    pub fn turn(&self, conn: &mut Db, repo: &Repo, ci: &Value, at: &str) -> Option<Notice> {
        if !self.keep_note(conn, CI, ci) {
            return None;
        }
        let was = self.note(conn, TURN);
        let (notice, kept) = Turn::at(repo, at).of(ci, was.as_ref());
        if !self.keep_note(conn, TURN, &kept) {
            return None;
        }
        notice
    }

    fn keep_note(&self, conn: &mut Db, kind: &str, value: &Value) -> bool {
        match keep::Keep::on(conn).note_put(kind, self.repo, &value.to_string()) {
            Ok(()) => true,
            Err(why) => {
                log::action(&why.line);
                false
            }
        }
    }
}

pub fn run_of(reads: &dyn GitHost, repo: &Repo, sha: &str, at: &str) -> Value {
    Ci::at(None, at).read(reads, repo, sha)
}

#[cfg(test)]
#[path = "tests/main.rs"]
mod tests;

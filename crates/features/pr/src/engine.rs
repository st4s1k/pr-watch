use prw_core::config::Settings;
use prw_core::state::State;
use prw_core::table::TableDef;
use prw_store::check::{AutoBranch, AutoWork, Round};
use prw_store::door;
use prw_store::fold::Fold;
use prw_store::keep;
use prw_store::pass::Pass;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::autofix::{FixOwner, TAKEN};
use crate::look::{Look, Reads};
use crate::picture::{Picture, Thread};
use crate::pr::Pr;

pub const PR: &str = "pr";
const PRIVATE: &str = "privreviewed";

pub struct PrivateHead;

impl PrivateHead {
    pub fn get(conn: &Db, key: &str) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(PRIVATE, key)
    }

    pub fn set(conn: &Db, key: &str, head: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(PRIVATE, key, head)
    }

    pub fn clear(conn: &Db, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(PRIVATE, key)
    }
}
pub const APP_DRAFT: &str = "app-draft";
pub const APP_READY: &str = "app-ready";
pub const STAGED_UNREAD: &str = "staged-unread";
pub const REBASED_SAME: &str = "rebased-same";
pub const ASKED: &str = "asked";
pub const CARRIED: &str = "review-carried";
pub const CONFLICT_UNMERGED: &str = "conflict-unmerged";
pub const REVIEW_MOVES: &str = "review-moves";
pub const REVIEW_END: &str = "review-end";
pub const PASS_SESSION: &str = "pass-session";
pub const PASS_SHORT: &str = "pass-short";
pub const PASS: &str = <Pass as State>::TABLE;

pub struct Beats<'a> {
    conn: &'a Db,
}

impl<'a> Beats<'a> {
    pub fn new(conn: &'a Db) -> Self {
        Self { conn }
    }

    pub fn of_session(&self, id: &str) -> i64 {
        self.of(SESSION_BEAT, id)
    }

    pub fn of_owner(&self, key: &str) -> i64 {
        self.of(OWNER_BEAT, key)
    }

    fn of(&self, note: &str, key: &str) -> i64 {
        keep::Keep::on(self.conn)
            .note_get(note, key)
            .ok()
            .flatten()
            .and_then(|text| text.parse().ok())
            .unwrap_or(0)
    }
}

pub const OWNER_BEAT: &str = "ownerbeat";
pub const SESSION_BEAT: &str = "sessionbeat";

pub const PASS_ENDED: &str = "pass-ended";
pub const PASS_ENDED_AT: &str = "pass-ended-at";

pub struct PassEnded;

impl PassEnded {
    pub fn keep(conn: &Db, key: &str, head: &str, now: i64) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(PASS_ENDED, key, head)?;
        keep::Keep::on(conn).note_put(PASS_ENDED_AT, key, &clock::stamp(now))
    }

    pub fn clear(conn: &Db, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(PASS_ENDED, key)
    }
}

pub struct Asked;

impl Asked {
    pub fn get(conn: &Db, key: &str) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(ASKED, key)
    }

    pub fn set(conn: &Db, key: &str, value: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(ASKED, key, value)
    }
}

pub struct AppReady;

impl AppReady {
    pub fn set(conn: &Db, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(APP_READY, key, "1")
    }

    pub fn clear(conn: &Db, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(APP_READY, key)
    }
}

pub struct PushNote;

impl PushNote {
    pub fn get(conn: &Db, key: &str) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(PUSH_NOTE, key)
    }

    pub fn set(conn: &Db, key: &str, text: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(PUSH_NOTE, key, text)
    }

    pub fn clear(conn: &Db, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(PUSH_NOTE, key)
    }
}

pub struct StagedMessage;

impl StagedMessage {
    pub fn get(conn: &Db, key: &str) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(STAGED_MESSAGE, key)
    }

    pub fn set(conn: &Db, key: &str, text: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(STAGED_MESSAGE, key, text)
    }

    pub fn clear(conn: &Db, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(STAGED_MESSAGE, key)
    }
}

pub struct StagedUnread;

impl StagedUnread {
    pub fn set(conn: &Db, key: &str, value: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(STAGED_UNREAD, key, value)
    }

    pub fn clear(conn: &Db, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(STAGED_UNREAD, key)
    }
}

pub struct TicketQuestions;

impl TicketQuestions {
    pub fn get(conn: &Db, key: &str) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(QUESTIONS, key)
    }

    pub fn set(conn: &Db, key: &str, text: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(QUESTIONS, key, text)
    }
}

pub const PASS_MARK: &str = "pass-mark";
pub const PUSH_NOTE: &str = "push_note";
pub const STAGED_MESSAGE: &str = "staged_message";
pub const QUESTIONS: &str = "ticket-questions";
pub const RERUN: &str = "rerun";
pub const MAIN_RED: &str = "mainred";
pub const MERGED_GONE: &str = "merged-gone";
pub const HAND_TICKED: &str = "hand-ticked";
pub const BRANCH_DELETED: &str = "branch-deleted";
pub const STOPPED_FROM: &str = "stopped-from";
pub const HELD_ASKED: &str = "held-asked";

pub fn main_key(pr_key: &str, base: &str) -> String {
    format!("{}:{base}", PrKey::repo_of(pr_key).unwrap_or(pr_key))
}

pub struct Ctx<'a> {
    pub conn: &'a mut Db,
    pub state_dir: &'a StateDir,
    pub reg: &'a Registry,
    pub now: i64,
    pub auto_work: AutoWork,
    pub auto_branch: AutoBranch,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    pub kind: &'static str,
    pub job: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waits {
    Nothing,
    SecondCheck,
}

#[derive(Clone, Debug)]
pub struct Answer {
    pub key: String,
    pub state: String,
    pub moved: bool,
    pub start: Option<Start>,
    pub kept: bool,
    pub parked: bool,
    pub waits: Waits,
    pub why: String,
}

impl Answer {
    pub fn new(key: &str, state: &str) -> Answer {
        Answer {
            key: key.into(),
            state: state.into(),
            moved: false,
            start: None,
            kept: false,
            parked: false,
            waits: Waits::Nothing,
            why: String::new(),
        }
    }

    pub fn json(&self) -> Value {
        let start = self
            .start
            .as_ref()
            .map(|start| json!({"kind": start.kind, "job": start.job}));
        json!({
            "key": self.key, "state": self.state, "moved": self.moved, "start": start,
            "kept": self.kept, "parked": self.parked, "why": self.why,
        })
    }

    pub fn line(&self) -> String {
        let how = if self.moved { "" } else { " (unchanged)" };
        let start = self
            .start
            .as_ref()
            .map(|start| format!(" · start {} {}", start.kind, start.job))
            .unwrap_or_default();
        let why = if self.why.is_empty() {
            String::new()
        } else {
            format!(" · {}", self.why)
        };
        format!("{}: {}{how}{start}{why}\n", self.key, self.state)
    }
}

impl<'a> Ctx<'a> {
    pub fn new(
        conn: &'a mut Db,
        reg: &'a Registry,
        state_dir: &'a StateDir,
        settings: &Settings,
    ) -> Ctx<'a> {
        Ctx {
            conn,
            state_dir,
            reg,
            now: clock::now(),
            auto_work: AutoWork {
                fix: settings.auto_fix(),
                push: settings.auto_push(),
            },
            auto_branch: AutoBranch {
                merge: settings.auto_merge(),
                rebase: settings.auto_rebase(),
            },
        }
    }

    pub fn of(round: &'a mut Round) -> Ctx<'a> {
        Ctx {
            conn: round.conn,
            state_dir: round.state_dir,
            reg: round.registry,
            now: round.now,
            auto_work: round.auto_work,
            auto_branch: round.auto_branch,
        }
    }

    pub fn round<'b>(
        &'b mut self,
        repos: &'b [Repo],
        failed: &'b [prw_store::check::FailedRepo],
        found: &'b mut Vec<Picture>,
    ) -> Round<'b> {
        Round {
            state_dir: self.state_dir,
            conn: self.conn,
            registry: self.reg,
            now: self.now,
            auto_work: self.auto_work,
            auto_branch: self.auto_branch,
            repos,
            failed,
            main_shas: Round::no_shas(),
            jira_me: None,
            found,
        }
    }
}

impl Reads for Ctx<'_> {
    fn db(&self) -> &Db {
        self.conn
    }

    fn registry(&self) -> &Registry {
        self.reg
    }
}

impl Ctx<'_> {
    pub fn catch_up(&mut self, began: std::time::Instant) {
        let spent = std::time::Duration::from_secs_f64(clock::elapsed(began).max(0.0)).as_secs();
        self.now += i64::try_from(spent).unwrap_or(0);
    }

    pub fn table(&self) -> Result<&TableDef, Failure> {
        self.reg.table(PR).ok_or_else(|| usage("no table pr"))
    }

    pub fn word(&self, id: &str) -> String {
        self.table()
            .ok()
            .and_then(|table| table.state(id))
            .map_or(id.to_string(), |state| state.word.to_string())
    }

    pub fn picture(&self, key: &str) -> Result<Picture, Failure> {
        Look {
            conn: self.conn,
            state_dir: self.state_dir,
            reg: self.reg,
            now: self.now,
            auto_work: self.auto_work,
            auto_branch: self.auto_branch,
        }
        .picture(key)
    }

    pub fn fix_took(&self, key: &str, since: i64) -> bool {
        FixOwner::of(self.conn, self.auto_work.fix)
            .noted(TAKEN, key, since)
            .is_some()
    }

    pub fn merged_to_read_again(&self, keep: i64) -> Result<Vec<String>, Failure> {
        let mut keys = Vec::new();
        for kept in door::KeyState::list(self.conn, self.reg, Some(PR))? {
            let on_the_list = Pr::parse(&kept.state) == Some(Pr::Merged)
                && self.now - clock::parse(&kept.since).unwrap_or(0) <= keep
                && keep::Keep::on(self.conn)
                    .note_get(MERGED_GONE, &kept.key)?
                    .is_none()
                && keep::Keep::on(self.conn)
                    .note_get(BRANCH_DELETED, &kept.key)?
                    .is_none();
            if on_the_list {
                let picture = self.picture(&kept.key)?;
                if picture.branch_state.branch_there && !picture.branch_state.fork {
                    keys.push(kept.key);
                }
            }
        }
        Ok(keys)
    }

    pub(crate) fn old_prefixes(repo: &Repo) -> Vec<String> {
        let bare = repo.repo.name();
        let mut starts = vec![format!("{}#", repo.repo), format!("{bare}#")];
        starts.dedup();
        starts.retain(|start| *start != format!("{}#", repo.name));
        starts
    }

    pub fn fold_old_rows(&mut self, repos: &[Repo]) -> Result<(), Failure> {
        let kept = door::KeyState::list(self.conn, self.reg, Some(PR))?;
        for repo in repos {
            for prefix in Ctx::old_prefixes(repo) {
                for row in &kept {
                    let old = row.key.strip_prefix(&prefix);
                    if let Some(number) = old.and_then(|number| number.parse().ok()) {
                        let new = PrKey::new(repo.name.clone(), number).to_string();
                        Fold::run(self.conn, &row.key, &new)?;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn mute_settled(&self, pictures: &mut [Picture]) {
        let conn = &*self.conn;
        for picture in pictures {
            let key = picture.key.clone();
            let settled = |id: &str| {
                keep::Keep::on(conn)
                    .note_get("said", &format!("{key}/{id}"))
                    .ok()
                    .flatten()
                    .is_some_and(|word| word.starts_with(Thread::UNCHANGED))
            };
            let (muted, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut picture.threads)
                .into_iter()
                .partition(|thread| thread.flags.approved && settled(&thread.id));
            picture.threads = kept;
            let counted =
                u32::try_from(muted.iter().filter(|thread| !thread.answered).count()).unwrap_or(0);
            picture.teammate_comments = picture.teammate_comments.saturating_sub(counted);
        }
    }
}

#[cfg(test)]
#[path = "tests/engine.rs"]
mod tests;

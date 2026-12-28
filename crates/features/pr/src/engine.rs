use std::rc::Rc;

use prw_core::config::Settings;
use prw_core::state::State;
use prw_core::table::TableDef;
use prw_store::check::{AutoBranch, AutoWork, Round};
use prw_store::decision::Change;
use prw_store::door;
use prw_store::fold::Fold;
use prw_store::keep;
use prw_store::pass::Pass;
use prw_store::registry::Registry;
use prw_store::store::{AsRx, Db, SqlError};
use prw_types::clock;
use prw_types::failure::{refused, usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::autofix::{FixOwner, TAKEN};
use crate::look::{Look, Reads};
use crate::picture::Picture;
use crate::pictureshelf::PictureShelf;
use crate::pr::Pr;
use crate::rules::engine::{EngineRule, MergedCandidate};

pub use prw_store::keep::PUSH_NOTE;

pub const PR: &str = "pr";
const PRIVATE: &str = "privreviewed";
const PRIVATE_ON: &str = "privreviewed-on";

pub struct PrivateHead;

impl PrivateHead {
    const NOTES: [&'static str; 2] = [PRIVATE, PRIVATE_ON];

    pub fn get(conn: &Db, key: &str) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(PRIVATE, key)
    }

    pub fn all(conn: &Db) -> Result<Vec<(String, String)>, Failure> {
        keep::Keep::on(conn).notes_under(PRIVATE, "")
    }

    pub fn on(conn: &Db, key: &str) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(PRIVATE_ON, key)
    }

    pub fn set(conn: &Db, key: &str, head: &str) -> Result<(), Failure> {
        if Self::get(conn, key)?.as_deref() == Some(head) {
            return Ok(());
        }
        let picture = Picture::kept(conn, key);
        let below = picture.map(|above| above.below(conn)).transpose()?;
        if let Some(base) = below.flatten().and_then(|below| below.head) {
            return Self::set_on(conn, key, head, base.as_str());
        }
        keep::Keep::on(conn).note_del(PRIVATE_ON, key)?;
        keep::Keep::on(conn).note_put(PRIVATE, key, head)
    }

    pub fn set_on(conn: &Db, key: &str, head: &str, base: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(PRIVATE_ON, key, base)?;
        keep::Keep::on(conn).note_put(PRIVATE, key, head)
    }

    pub fn clear(conn: &Db, key: &str) -> Result<(), Failure> {
        for kind in Self::NOTES {
            keep::Keep::on(conn).note_del(kind, key)?;
        }
        Ok(())
    }

    pub fn clears(key: &str) -> [Change; 2] {
        Self::NOTES.map(|kind| Change::Clear {
            kind,
            key: key.into(),
        })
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
        if keep::Keep::on(conn).note_get(STAGED_UNREAD, key)?.is_none() {
            return Ok(());
        }
        keep::Keep::on(conn).note_del(STAGED_UNREAD, key)
    }
}

pub struct TicketQuestions;

impl TicketQuestions {
    pub fn all(conn: &impl AsRx, key: &str) -> Result<Vec<Value>, Failure> {
        keep::Keep::on(conn)
            .note_get(QUESTIONS, key)
            .and_then(|text| {
                text.map_or_else(
                    || Ok(Vec::new()),
                    |text| serde_json::from_str(&text).map_err(refused),
                )
            })
            .map_err(|why| Failure {
                line: format!("{key}'s questions cannot be read: {why}"),
                ..why
            })
    }

    pub fn change<T, E: From<SqlError> + From<Failure>>(
        conn: &Db,
        key: &str,
        work: impl FnOnce(&mut Vec<Value>) -> Result<T, E>,
    ) -> Result<T, E> {
        conn.write(|tx| {
            let kept = Self::all(tx, key)?;
            let mut all = kept.clone();
            let done = work(&mut all)?;
            if all != kept {
                keep::put_note(tx, QUESTIONS, key, &Value::Array(all).to_string())?;
            }
            Ok(done)
        })
    }

    fn next_id(all: &[Value]) -> String {
        let highest = all
            .iter()
            .filter_map(|one| one["id"].as_str()?.strip_prefix('q')?.parse::<u64>().ok())
            .max()
            .unwrap_or(0);
        format!("q{}", highest + 1)
    }

    pub fn add(all: &mut Vec<Value>, mut one: Value) -> String {
        let id = Self::next_id(all);
        one["id"] = json!(id);
        all.push(one);
        id
    }
}

pub const PASS_MARK: &str = "pass-mark";
pub const STAGED_MESSAGE: &str = "staged_message";
pub const QUESTIONS: &str = "ticket-questions";
pub const RERUN: &str = "rerun";
pub const MAIN_RED: &str = "mainred";
pub const MERGED_GONE: &str = "merged-gone";
pub const HAND_TICKED: &str = "hand-ticked";
pub const BRANCH_DELETED: &str = "branch-deleted";
pub const STOPPED_FROM: &str = "stopped-from";
pub const HELD_ASKED: &str = "held-asked";
pub const GATE_NOTE: &str = "pr-gate";

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PrGate {
    pub resume_to: String,
    pub limit: String,
    pub until: i64,
}

impl PrGate {
    pub fn resume_state(&self) -> Option<Pr> {
        Pr::parse(&self.resume_to)
    }

    pub fn until_words(until: i64, now: i64) -> String {
        format!("until {}", clock::when(until, now))
    }

    pub fn row_words(until: i64, now: i64) -> String {
        format!("Waiting for gate · {}", Self::until_words(until, now))
    }

    pub fn read(conn: &Db, key: &str) -> Result<Option<Self>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(GATE_NOTE, key)?
            .and_then(|text| serde_json::from_str(&text).ok()))
    }

    pub fn keep(conn: &Db, key: &str, gate: &Self) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(GATE_NOTE, key, &json!(gate).to_string())
    }

    pub fn clear(conn: &Db, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(GATE_NOTE, key)
    }
}

pub fn main_key(pr_key: &str, base: &str) -> String {
    format!("{}:{base}", PrKey::repo_of(pr_key).unwrap_or(pr_key))
}

pub struct Ctx<'a> {
    pub conn: &'a mut Db,
    pub state_dir: &'a StateDir,
    pub reg: &'a Registry,
    pub now: i64,
    pub settings: Settings,
    pub auto_work: AutoWork,
    pub auto_branch: AutoBranch,
    pub pictures: PictureShelf,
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

#[derive(Clone, Debug, PartialEq)]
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
            settings: settings.clone(),
            auto_work: AutoWork::of(settings),
            auto_branch: AutoBranch::of(settings),
            pictures: PictureShelf::new(),
        }
    }

    #[cfg(any(test, feature = "mocks"))]
    pub fn at(conn: &'a mut Db, reg: &'a Registry, state_dir: &'a StateDir, now: i64) -> Ctx<'a> {
        Ctx {
            conn,
            state_dir,
            reg,
            now,
            settings: Settings::of(state_dir),
            auto_work: AutoWork::default(),
            auto_branch: AutoBranch::default(),
            pictures: PictureShelf::new(),
        }
    }

    pub fn of(round: &'a mut Round) -> Ctx<'a> {
        let pictures = PictureShelf::from_round(round);
        Ctx {
            conn: round.conn,
            state_dir: round.state_dir,
            reg: round.registry,
            now: round.now,
            settings: round.settings.clone(),
            auto_work: round.auto_work,
            auto_branch: round.auto_branch,
            pictures,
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
            settings: self.settings.clone(),
            auto_work: self.auto_work,
            auto_branch: self.auto_branch,
            repos,
            failed,
            cut_prs: &[],
            left_behind: Vec::new(),
            main_shas: Round::no_shas(),
            jira_me: None,
            jira_updated: None,
            pictures: &self.pictures,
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
        self.catch_up_from(self.now, began);
    }

    pub fn catch_up_from(&mut self, now: i64, began: std::time::Instant) {
        self.now = self.now.max(now + clock::seconds_since(began));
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
        self.look().picture(key)
    }

    pub fn shared_picture(&self, key: &str) -> Result<Rc<Picture>, Failure> {
        self.look().shared_picture(key)
    }

    pub fn fresh_picture(&self, key: &str) -> Result<Picture, Failure> {
        self.look().fresh_picture(key)
    }

    fn look(&self) -> Look<'_> {
        Look {
            conn: self.conn,
            state_dir: self.state_dir,
            reg: self.reg,
            now: self.now,
            settings: self.settings.clone(),
            auto_work: self.auto_work,
            auto_branch: self.auto_branch,
            pictures: self.pictures.clone(),
        }
    }

    pub fn fix_took(&self, key: &str, since: i64) -> bool {
        FixOwner::of(self.conn, self.auto_work.fix)
            .noted(TAKEN, key, since)
            .is_some()
    }

    pub fn merged_to_read_again(&self, keep: i64) -> Result<Vec<String>, Failure> {
        let mut keys = Vec::new();
        for kept in door::KeyState::list(self.conn, self.reg, Some(PR))? {
            let has_merged_gone = keep::Keep::on(self.conn)
                .note_get(MERGED_GONE, &kept.key)?
                .is_some();
            let has_branch_deleted = keep::Keep::on(self.conn)
                .note_get(BRANCH_DELETED, &kept.key)?
                .is_some();
            let candidate = MergedCandidate {
                key: kept.key,
                state: Pr::parse(&kept.state),
                since: clock::parse(&kept.since),
                has_merged_gone,
                has_branch_deleted,
            };
            if EngineRule::on_merged_list(&candidate, self.now, keep) {
                let picture = self.shared_picture(&candidate.key)?;
                if EngineRule::needs_branch_read(&picture) {
                    keys.push(candidate.key);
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
                        self.pictures.forget(&row.key);
                        self.pictures.forget(&new);
                    }
                }
            }
        }
        Ok(())
    }

    pub fn mute_settled(&self, pictures: &mut [Picture]) {
        let conn = &*self.conn;
        EngineRule::mute_settled(pictures, |key, id| {
            keep::Keep::on(conn)
                .note_get("said", &format!("{key}/{id}"))
                .ok()
                .flatten()
        });
    }
}

#[cfg(test)]
#[path = "tests/engine.rs"]
mod tests;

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
use crate::call;
use crate::fact::{Fact, BEFORE_FACT, CALLED_FOR};
use crate::items::{ItemRow, DETAIL};
use crate::jobs::Job;
use crate::picture::{Mark, Picture, Thread};
use crate::pr::Pr;
use crate::refusal::Refusal;
use crate::request::PullRequest;
use crate::waits::Held;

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
        failed: &'b [(String, String)],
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
        let mut picture = match keep::Keep::on(self.conn).picture(PR, key)? {
            Some(facts) => serde_json::from_str(&facts)
                .map_err(|why| usage(format!("the picture of {key} is not readable: {why}")))?,
            None => Picture {
                key: key.into(),
                mine: true,
                ..Picture::default()
            },
        };
        picture.talk.change_asked = keep::Keep::on(self.conn).change_open(key)?;
        picture.handed = u32::try_from(
            ItemRow::list(self, key)?
                .iter()
                .filter(|row| row.kind == "change" && row.state == "open")
                .count(),
        )
        .unwrap_or(u32::MAX);
        picture.findings = picture
            .findings
            .max(u32::try_from(ItemRow::open_findings(self, key)?.len()).unwrap_or(u32::MAX));
        let debating = crate::debate::Debate::of(key).debating(self)?;
        picture.debating = u32::try_from(debating.len()).unwrap_or(u32::MAX);
        picture.talk.debate_unread = debating.iter().any(|(_, unread)| *unread);
        picture.private_head = PrivateHead::get(self.conn, key)?.and_then(|sha| sha.parse().ok());
        picture.read_app_draft(self.conn);
        let settings = Settings::of(self.state_dir);
        picture.pass.active = Pass::is_active(self.conn, key)?;
        let own = keep::Keep::on(self.conn).switch(key, keep::AUTO_REVIEW)?;
        let auto = own.unwrap_or_else(|| {
            key.parse::<PrKey>()
                .ok()
                .and_then(|pr| pr.repo_name())
                .or_else(|| key.parse::<prw_types::reponame::RepoName>().ok())
                .is_some_and(|repo| settings.repo_review_on(&repo))
        }) && settings
            .review_max_lines()
            .is_none_or(|max| picture.size <= max);
        picture.pass.coming = picture.pass.active || (picture.mine && auto);
        picture.ended_head = keep::Keep::on(self.conn)
            .note_get(PASS_ENDED, key)?
            .and_then(|sha| sha.parse().ok());
        picture.marked = keep::Keep::on(self.conn)
            .note_get(PASS_MARK, key)?
            .and_then(|kept| serde_json::from_str::<Mark>(&kept).ok())
            .filter(|mark| mark.head == picture.head)
            .unwrap_or_default();
        picture.staged.fixes = Picture::fix_staged(self.conn, key)?;
        picture.staged.unread = picture.staged.fixes
            && keep::Keep::on(self.conn)
                .note_get(STAGED_UNREAD, key)?
                .is_some();
        picture.staged.hold_push = !(self.auto_work.push
            && keep::Keep::on(self.conn)
                .switch(key, "auto_push")?
                .unwrap_or(false));
        self.merge_facts(&mut picture)?;
        Ok(picture)
    }

    fn merge_facts(&self, picture: &mut Picture) -> Result<(), Failure> {
        let key = picture.key.as_str();
        picture.check_flags.rerun_due = picture.checks.failing > 0
            && keep::Keep::on(self.conn).note_get(RERUN, key)?.as_deref()
                != Some(picture.head_str());
        picture.merge_flags.retry =
            Refusal::of(self.conn, key)?.is_none_or(|refusal| !refusal.yours(picture.head_str()));
        picture.check_flags.main_red = keep::Keep::on(self.conn)
            .note_get(MAIN_RED, &main_key(key, &picture.base))?
            .is_some();
        picture.held = Held::of(self.conn, picture)?.map(|held| held.text);
        let kept = door::Kept::read(self.conn, PR, key)?;
        picture.check_flags.called = kept.as_ref().is_some_and(|kept| {
            Pr::parse(&kept.state) == Some(Pr::YourCall)
                && Job::of_call(&kept.why) == Some(Job::Check)
        });
        if let Some(kept) = kept {
            picture.last_fact = Fact::noted(self.conn, BEFORE_FACT, key, kept.since)?;
            let unnoted = call::for_open_work(&kept.why).then_some(Fact::Findings);
            picture.called_for = Fact::noted(self.conn, CALLED_FOR, key, kept.since)?.or(unnoted);
        }
        let off = !(self.auto_branch.merge
            && keep::Keep::on(self.conn)
                .switch(key, "auto_merge")?
                .unwrap_or(true));
        picture.merge_flags.hold = off || (picture.approvals > 0 && self.built_on_open(picture)?);
        let card_rebase = keep::Keep::on(self.conn)
            .switch(key, "auto_rebase")?
            .unwrap_or(true);
        let from_rebase = door::MoveRow::last(self.conn, PR, key)?.is_some_and(|row| {
            matches!(
                Pr::parse(&row.from),
                Some(Pr::BehindMain | Pr::ConflictsWithMain)
            )
        });
        picture.merge_flags.rebase_lifts = self.auto_branch.rebase
            && card_rebase
            && Settings::of(self.state_dir).working_at(self.now)
            && !from_rebase;
        Ok(())
    }

    fn built_on_open(&self, picture: &Picture) -> Result<bool, Failure> {
        for key in PullRequest::open_keys(self)? {
            if key == picture.key || !PrKey::same_repo(&picture.key, &key) {
                continue;
            }
            let theirs: Option<Picture> = keep::Keep::on(self.conn)
                .picture(PR, &key)?
                .and_then(|facts| serde_json::from_str(&facts).ok());
            if theirs.is_some_and(|other| !other.branch.is_empty() && other.branch == picture.base)
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn fix_took(&self, key: &str, since: i64) -> bool {
        FixOwner::of(self.conn, self.auto_work.fix)
            .noted(TAKEN, key, since)
            .is_some()
    }

    pub fn existing(&self, pr: &str, id: &str) -> bool {
        keep::Keep::on(self.conn)
            .note_get(DETAIL, &format!("{pr}/{id}"))
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .is_some_and(|detail| detail["existing"] == true)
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

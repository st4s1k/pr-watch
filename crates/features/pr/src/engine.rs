use prw_core::check::Round;
use prw_core::clock;
use prw_core::config::Settings;
use prw_core::door;
use prw_core::fold::Fold;
use prw_core::keep;
use prw_core::pass::Pass;
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::state::State;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::{Registry, TableDef};
use prw_core::wire::{usage, Failure};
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
pub const PRIVATE: &str = "privreviewed";
pub const STAGED_UNREAD: &str = "staged-unread";
pub const REBASED_SAME: &str = "rebased-same";
pub const CARRIED: &str = "review-carried";
pub const REVIEW_MOVES: &str = "review-moves";
pub const REVIEW_END: &str = "review-end";
pub const PASS_SESSION: &str = "pass-session";
pub const PASS_SHORT: &str = "pass-short";
pub const PASS: &str = <Pass as State>::TABLE;

pub fn pass_active(conn: &Connection, key: &str) -> Result<bool, Failure> {
    Ok(door::Kept::read(conn, PASS, key)?
        .and_then(|kept| Pass::parse(&kept.state))
        .is_some_and(Pass::is_coming))
}

pub struct Beats<'a> {
    conn: &'a Connection,
}

impl<'a> Beats<'a> {
    pub fn new(conn: &'a Connection) -> Self {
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
    pub fn keep(conn: &Connection, key: &str, head: &str, now: i64) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(PASS_ENDED, key, head)?;
        keep::Keep::on(conn).note_put(PASS_ENDED_AT, key, &clock::stamp(now))
    }
}

pub const PASS_MARK: &str = "pass-mark";
pub const REPLY_POSTED_AT: &str = "reply-posted-at";
pub const REPLY_UNSURE: &str = "reply-unsure";
pub const PUSH_NOTE: &str = "push_note";
pub const PUSH_NOTE_DUE: &str = "push_note_due";
pub const STAGED_MESSAGE: &str = "staged_message";
pub const QUESTIONS: &str = "ticket-questions";
pub const RERUN: &str = "rerun";
pub const MAIN_RED: &str = "mainred";
pub const MERGED_GONE: &str = "merged-gone";
pub const BRANCH_DELETED: &str = "branch-deleted";

pub fn main_key(pr_key: &str, base: &str) -> String {
    format!("{}:{base}", PrKey::repo_of(pr_key).unwrap_or(pr_key))
}

pub struct Ctx<'a> {
    pub conn: &'a mut Connection,
    pub state_dir: &'a StateDir,
    pub reg: &'a Registry,
    pub now: i64,
    pub auto_fix: bool,
    pub auto_push: bool,
    pub auto_merge: bool,
    pub auto_rebase: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    pub kind: &'static str,
    pub job: String,
}

#[derive(Clone, Debug)]
pub struct Answer {
    pub key: String,
    pub state: String,
    pub moved: bool,
    pub start: Option<Start>,
    pub kept: bool,
    pub parked: bool,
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
        conn: &'a mut Connection,
        reg: &'a Registry,
        state_dir: &'a StateDir,
        settings: &Settings,
    ) -> Ctx<'a> {
        Ctx {
            conn,
            state_dir,
            reg,
            now: clock::now(),
            auto_fix: settings.auto_fix(),
            auto_push: settings.auto_push(),
            auto_merge: settings.auto_merge(),
            auto_rebase: settings.auto_rebase(),
        }
    }

    pub fn of(round: &'a mut Round) -> Ctx<'a> {
        Ctx {
            conn: round.conn,
            state_dir: round.state_dir,
            reg: round.registry,
            now: round.now,
            auto_fix: round.auto_work.fix,
            auto_push: round.auto_work.push,
            auto_merge: round.auto_branch.merge,
            auto_rebase: round.auto_branch.rebase,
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
            auto_work: prw_core::check::AutoWork {
                fix: self.auto_fix,
                push: self.auto_push,
            },
            auto_branch: prw_core::check::AutoBranch {
                merge: self.auto_merge,
                rebase: self.auto_rebase,
            },
            repos,
            failed,
            found,
        }
    }
}

impl Ctx<'_> {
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
        picture.change_asked = keep::Keep::on(self.conn).change_open(key)?;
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
        picture.debate_unread = debating.iter().any(|(_, unread)| *unread);
        picture.private_head = keep::Keep::on(self.conn)
            .note_get(PRIVATE, key)?
            .unwrap_or_default();
        let settings = Settings::of(self.state_dir);
        picture.pass_active = pass_active(self.conn, key)?;
        let auto = settings.repo_review_on(PrKey::repo_of(key).unwrap_or(key))
            && settings
                .review_max_lines()
                .is_none_or(|max| picture.size <= max);
        picture.pass_coming = picture.pass_active || (picture.mine && auto);
        picture.ended_head = keep::Keep::on(self.conn)
            .note_get(PASS_ENDED, key)?
            .unwrap_or_default();
        picture.marked = keep::Keep::on(self.conn)
            .note_get(PASS_MARK, key)?
            .and_then(|kept| serde_json::from_str::<Mark>(&kept).ok())
            .filter(|mark| mark.head == picture.head)
            .unwrap_or_default();
        picture.staged_fixes = Picture::fix_staged(self.conn, key)?;
        picture.staged_unread = picture.staged_fixes
            && keep::Keep::on(self.conn)
                .note_get(STAGED_UNREAD, key)?
                .is_some();
        picture.hold_push = !(self.auto_push
            && keep::Keep::on(self.conn)
                .switch(key, "auto_push")?
                .unwrap_or(false));
        self.merge_facts(&mut picture)?;
        Ok(picture)
    }

    fn merge_facts(&self, picture: &mut Picture) -> Result<(), Failure> {
        let key = picture.key.as_str();
        picture.rerun_due = picture.checks.failing > 0
            && keep::Keep::on(self.conn).note_get(RERUN, key)?.as_deref()
                != Some(picture.head.as_str());
        picture.retry_merge =
            Refusal::of(self.conn, key)?.is_none_or(|refusal| !refusal.yours(&picture.head));
        picture.main_red = keep::Keep::on(self.conn)
            .note_get(MAIN_RED, &main_key(key, &picture.base))?
            .is_some();
        picture.held = Held::of(self.conn, picture)?.map(|held| held.text);
        let kept = door::Kept::read(self.conn, PR, key)?;
        picture.check_called = kept.as_ref().is_some_and(|kept| {
            Pr::parse(&kept.state) == Some(Pr::YourCall)
                && Job::of_call(&kept.why) == Some(Job::Check)
        });
        if let Some(kept) = kept {
            picture.last_fact = Fact::noted(self.conn, BEFORE_FACT, key, kept.since)?;
            let unnoted = call::for_open_work(&kept.why).then_some(Fact::Findings);
            picture.called_for = Fact::noted(self.conn, CALLED_FOR, key, kept.since)?.or(unnoted);
        }
        let off = !(self.auto_merge
            && keep::Keep::on(self.conn)
                .switch(key, "auto_merge")?
                .unwrap_or(true));
        picture.hold_merge = off || (picture.approvals > 0 && self.built_on_open(picture)?);
        let card_rebase = keep::Keep::on(self.conn)
            .switch(key, "auto_rebase")?
            .unwrap_or(true);
        let from_rebase = door::MoveRow::last(self.conn, PR, key)?.is_some_and(|row| {
            matches!(
                Pr::parse(&row.from),
                Some(Pr::BehindMain | Pr::ConflictsWithMain)
            )
        });
        picture.rebase_lifts = self.auto_rebase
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
        FixOwner::of(self.conn, self.auto_fix)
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
                if picture.branch_there && !picture.fork {
                    keys.push(kept.key);
                }
            }
        }
        Ok(keys)
    }

    pub(crate) fn old_prefixes(repo: &Repo) -> Vec<String> {
        let bare = repo.repo.rsplit('/').next().unwrap_or(&repo.repo);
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
                        let new = PrKey::new(&repo.name, number).to_string();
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
                .partition(|thread| thread.approved && settled(&thread.id));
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

//! What every word of the PR's flow shares: the call's context, the answer, a move through the door that names the
//! owner to start, and the picture as it is now.
use prw_core::door::{self, Call, Kept, Moved};
use prw_core::keep;
use prw_core::store::Connection;
use prw_core::table::{Registry, TableDef, Who};
use prw_core::wire::{refused, usage, Failure};
use serde_json::{json, Value};

use crate::autofix;
use crate::event::PrEvent;
use crate::flow;
use crate::jobs::Job;
use crate::picture::{Mark, Picture};
use crate::pr::{self, Pr};
use crate::waits;

pub const PR: &str = "pr";
/// The note of the head the private review of your own PR read last (key: the PR).
pub const PRIVATE: &str = "privreviewed";
/// The note that the staged fixes wait for the private review to read them (key: the PR). Put when a fix session says
/// its fixes are staged and Private review is on; the review's end takes it away.
pub const STAGED_UNREAD: &str = "staged-unread";
/// The note (key: `<pr>/<head>`) that a head is the earlier head `value` with its patches unchanged, after a rebase.
pub const REBASED_SAME: &str = "rebased-same";
/// The table of the review passes (the reviews crate owns it).
pub const PASS: &str = "pass";

/// Whether the key's review pass is coming: queued, running or paused.
pub fn pass_active(conn: &Connection, key: &str) -> Result<bool, Failure> {
    Ok(door::read(conn, PASS, key)?
        .is_some_and(|kept| matches!(kept.state.as_str(), "queued" | "running" | "paused")))
}

/// The head each review pass ended on (kept by the reviews).
pub const PASS_ENDED: &str = "pass-ended";
/// When it ended (the stamp), for the card's "reviewed at".
pub const PASS_ENDED_AT: &str = "pass-ended-at";
/// What the last pass began with (a `Mark`, key: the PR): news is what came after it.
pub const PASS_MARK: &str = "pass-mark";
/// When a reply went up, and that its post got no answer (it may be there: the next try reads the thread first);
/// both kept at `<PR>/<thread>` for the card.
pub const REPLY_POSTED_AT: &str = "reply-posted-at";
pub const REPLY_UNSURE: &str = "reply-unsure";
/// A ticket's questions for others (the tickets crate writes them; the cards read the ones that block).
pub const QUESTIONS: &str = "ticket-questions";
/// The note of the head a red required check was run again at (key: the PR).
pub const RERUN: &str = "rerun";
/// The note that the base branch's own checks are red (key: `<repo>:<base>`).
pub const MAIN_RED: &str = "mainred";

/// The key of a PR's base branch in the notes: `<repo>:<base>`.
pub fn main_key(pr_key: &str, base: &str) -> String {
    format!("{}:{base}", pr_key.split('#').next().unwrap_or_default())
}

pub struct Ctx<'a> {
    pub conn: &'a mut Connection,
    pub reg: &'a Registry,
    pub now: i64,
    /// The global Auto-fix switch (`auto_fix.on`, on by default); each PR's own switch comes on top.
    pub auto_fix: bool,
    /// The global Auto-push switch (`auto_push.on`, on by default); each PR's own switch comes on top.
    pub auto_push: bool,
    /// The global Auto-merge switch (`auto_merge.on`, off by default); each PR's own switch comes on top.
    pub auto_merge: bool,
}

/// The job whose owner must start: its kind and its id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    pub kind: &'static str,
    pub job: String,
}

/// What a call did to one PR.
#[derive(Clone, Debug)]
pub struct Answer {
    pub key: String,
    pub state: String,
    pub moved: bool,
    pub start: Option<Start>,
    /// A done that waits for its turn was kept, not acted on.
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

impl Ctx<'_> {
    pub fn table(&self) -> Result<&TableDef, Failure> {
        self.reg.table(PR).ok_or_else(|| usage("no table pr"))
    }

    /// The word the page shows for a state id.
    pub fn word(&self, id: &str) -> String {
        self.table()
            .ok()
            .and_then(|table| table.state(id))
            .map_or(id.to_string(), |state| state.word.to_string())
    }

    /// The key's row, or a refusal when prw keeps nothing for it.
    pub fn row(&self, key: &str) -> Result<(Kept, Pr), Failure> {
        let kept = door::read(self.conn, PR, key)?
            .ok_or_else(|| refused(format!("{key} has no state kept: send its picture first")))?;
        let state = pr::parse(&kept.state).ok_or_else(|| {
            refused(format!(
                "{key} is in {}, no state of the PR table",
                kept.state
            ))
        })?;
        Ok((kept, state))
    }

    /// The latest picture of the key with the facts prw keeps: a change asked, fixes staged.
    pub fn picture(&self, key: &str) -> Result<Picture, Failure> {
        let mut picture = match keep::picture(self.conn, PR, key)? {
            Some(facts) => serde_json::from_str(&facts)
                .map_err(|why| usage(format!("the picture of {key} is not readable: {why}")))?,
            None => Picture {
                key: key.into(),
                mine: true,
                ..Picture::default()
            },
        };
        picture.change_asked = keep::change_open(self.conn, key)?;
        picture.handed = u32::try_from(
            crate::items::list(self, key)?
                .iter()
                .filter(|row| row.kind == "change" && row.state == "open")
                .count(),
        )
        .unwrap_or(u32::MAX);
        // a finding of the private review is an item: it holds the PR in Fixing like a thread of yours
        picture.findings = picture
            .findings
            .max(crate::items::open_findings(self, key)?);
        let debating = crate::debate::debating(self, key)?;
        picture.debating = u32::try_from(debating.len()).unwrap_or(u32::MAX);
        picture.debate_unread = debating.iter().any(|(_, unread)| *unread);
        picture.private_head = keep::note_get(self.conn, PRIVATE, key)?.unwrap_or_default();
        picture.pass_active = pass_active(self.conn, key)?;
        picture.ended_head = keep::note_get(self.conn, PASS_ENDED, key)?.unwrap_or_default();
        picture.marked = keep::note_get(self.conn, PASS_MARK, key)?
            .and_then(|kept| serde_json::from_str::<Mark>(&kept).ok())
            .filter(|mark| mark.head == picture.head)
            .unwrap_or_default();
        picture.staged_fixes = keep::items_in(self.conn, key, "staged")? > 0
            || keep::staged(self.conn, key)?.is_some();
        picture.staged_unread =
            picture.staged_fixes && keep::note_get(self.conn, STAGED_UNREAD, key)?.is_some();
        picture.hold_push =
            !(self.auto_push && keep::switch(self.conn, key, "auto_push")?.unwrap_or(false));
        self.merge_facts(&mut picture)?;
        Ok(picture)
    }

    /// The facts of a PR's way to the merge that prw keeps: a red check run again at this head, the base's own checks
    /// red, Auto-merge off, a wait that holds it.
    fn merge_facts(&self, picture: &mut Picture) -> Result<(), Failure> {
        let key = picture.key.as_str();
        picture.rerun_due = picture.checks.failing > 0
            && keep::note_get(self.conn, RERUN, key)?.as_deref() != Some(picture.head.as_str());
        picture.main_red =
            keep::note_get(self.conn, MAIN_RED, &main_key(key, &picture.base))?.is_some();
        picture.held = waits::held(self.conn, picture)?.map(|held| held.text);
        let off = !(self.auto_merge && keep::switch(self.conn, key, "auto_merge")?.unwrap_or(true));
        picture.hold_merge = off || (picture.approvals > 0 && self.built_on_open(picture)?);
        Ok(())
    }

    /// The PR's base is the branch of another open PR of the same repo: its base merges it, never itself.
    fn built_on_open(&self, picture: &Picture) -> Result<bool, Failure> {
        let prefix = format!("{}#", picture.key.split('#').next().unwrap_or_default());
        for key in crate::pictures::open_keys(self)? {
            if key == picture.key || !key.starts_with(&prefix) {
                continue;
            }
            let theirs: Option<Picture> = keep::picture(self.conn, PR, &key)?
                .and_then(|facts| serde_json::from_str(&facts).ok());
            if theirs.is_some_and(|other| !other.branch.is_empty() && other.branch == picture.base)
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Move the key from `from` to `to` as `who`, through the door, at the version just read. The state that runs a
    /// job gets its id on the row; the answer names the owner to start.
    pub fn advance(
        &mut self,
        key: &str,
        from: &Kept,
        to: Pr,
        who: Who,
        why: &str,
    ) -> Result<Answer, Failure> {
        let event = flow::event(self.table()?, &from.state, pr::id(to), who)
            .unwrap_or_else(|| PrEvent::entering(to));
        let call = Call {
            tbl: PR,
            key,
            event: event.as_str(),
            by: who.word(),
            version: Some(from.version),
            why: Some(why),
            job_kind: Job::kind_in(to),
        };
        let moved = door::move_key(self.conn, self.reg, &call, self.now)?;
        let mut answer = Answer::new(key, pr::id(to));
        if let Moved::Moved { job, .. } = moved {
            answer.moved = true;
            answer.start = Job::kind_in(to).map(|kind| Start { kind, job });
            self.after(key, to)?;
        }
        Ok(answer)
    }

    /// What follows from a key entering `to`: a change asked is taken by Reworking; a PR that ended closes its items.
    fn after(&mut self, key: &str, to: Pr) -> Result<(), Failure> {
        match to {
            Pr::Reworking => keep::clear_change(self.conn, key),
            Pr::Merged | Pr::Closed => crate::items::close(self, key),
            Pr::Draft
            | Pr::InReview
            | Pr::Fixing
            | Pr::WaitsForGitHub
            | Pr::Pushing
            | Pr::Staged
            | Pr::YourCall
            | Pr::Held
            | Pr::BehindMain
            | Pr::ConflictsWithMain
            | Pr::CheckFailing
            | Pr::Merging
            | Pr::MergeRefused => Ok(()),
        }
    }

    /// A key past its state's time limit parks with one line. Ok(true): it parked now.
    pub fn park_if_overdue(&mut self, key: &str) -> Result<bool, Failure> {
        let Some(kept) = door::read(self.conn, PR, key)? else {
            return Ok(false);
        };
        // a review coming is the wait of the pass, which has its own limits
        if kept.state == "in_review" && pass_active(self.conn, key)? {
            return Ok(false);
        }
        let state = self.table()?.state(&kept.state).copied();
        let state =
            state.map(|def| autofix::lived(self.conn, self.auto_fix, (PR, key, kept.since), def));
        match state {
            Some(def) if !kept.parked && def.overdue(kept.since, self.now) => {
                let minutes = def.limit.unwrap_or(0);
                let line = format!("{} for over {minutes} minutes: parked", def.word);
                door::park(self.conn, PR, key, &line)
            }
            Some(_) | None => Ok(false),
        }
    }
}

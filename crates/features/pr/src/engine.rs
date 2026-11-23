//! What every word of the PR's flow shares: the call's context, the answer, a move through the door that names the
//! owner to start, and the picture as it is now.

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
use crate::fact::{Fact, BEFORE_FACT, CALLED_FOR};
use crate::items::{ItemRow, DETAIL};
use crate::jobs::Job;
use crate::picture::{Mark, Picture, Thread};
use crate::pr::Pr;
use crate::refusal::Refusal;
use crate::request::PullRequest;
use crate::waits::Held;

pub const PR: &str = "pr";
/// The note of the head the private review of your own PR read last (key: the PR).
pub const PRIVATE: &str = "privreviewed";
/// The note that the staged fixes wait for the private review to read them (key: the PR). Put when a fix session says
/// its fixes are staged and Private review is on; the review's end takes it away.
pub const STAGED_UNREAD: &str = "staged-unread";
/// The note (key: `<pr>/<head>`) that a head is the earlier head `value` with its patches unchanged, after a rebase.
pub const REBASED_SAME: &str = "rebased-same";
/// The note (key: the PR) that the private review moved to a head whose patches were the same: `{from, to, base, main}`,
/// the heads and the base the card says "carried over" from.
pub const CARRIED: &str = "review-carried";
/// The notes of a review pass that the reviews crate writes and the session watch reads, to say what a review's session
/// still owes: the steps entered (key: the PR), the end-pass posting (key: the PR), the session that runs the pass (key:
/// the PR) and the short pass queued or running (key: the PR, value `<kind key>\t<what made it due>`).
pub const REVIEW_MOVES: &str = "review-moves";
pub const REVIEW_END: &str = "review-end";
pub const PASS_SESSION: &str = "pass-session";
pub const PASS_SHORT: &str = "pass-short";
/// The table of the review passes (the reviews crate owns it).
pub const PASS: &str = <Pass as State>::TABLE;

/// Whether the key's review pass is coming: queued, running or paused.
pub fn pass_active(conn: &Connection, key: &str) -> Result<bool, Failure> {
    Ok(door::Kept::read(conn, PASS, key)?
        .and_then(|kept| Pass::parse(&kept.state))
        .is_some_and(Pass::is_coming))
}

/// The signs of life the session watch wrote (the notes `ownerbeat` and `sessionbeat`); 0 when none did.
pub struct Beats<'a> {
    conn: &'a Connection,
}

impl<'a> Beats<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// When a session last showed a sign of life (key: its id).
    pub fn of_session(&self, id: &str) -> i64 {
        self.of(SESSION_BEAT, id)
    }

    /// When the session that works the PR last showed a sign of life.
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

/// The note of the latest beat of the session that works a PR (key: the PR): the session watch writes it each minute.
/// The clock of a PR In review with no pass counts from it.
pub const OWNER_BEAT: &str = "ownerbeat";
/// The note of the latest beat of one session (key: its id).
pub const SESSION_BEAT: &str = "sessionbeat";

/// The head each review pass ended on (kept by the reviews).
pub const PASS_ENDED: &str = "pass-ended";
/// When it ended (the stamp), for the card's "reviewed at".
pub const PASS_ENDED_AT: &str = "pass-ended-at";

pub struct PassEnded;

impl PassEnded {
    pub fn keep(conn: &Connection, key: &str, head: &str, now: i64) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(PASS_ENDED, key, head)?;
        keep::Keep::on(conn).note_put(PASS_ENDED_AT, key, &clock::stamp(now))
    }
}

/// What the last pass began with (a `Mark`, key: the PR): news is what came after it.
pub const PASS_MARK: &str = "pass-mark";
/// When a reply went up, and that its post got no answer (it may be there: the next try reads the thread first);
/// both kept at `<PR>/<thread>` for the card.
pub const REPLY_POSTED_AT: &str = "reply-posted-at";
pub const REPLY_UNSURE: &str = "reply-unsure";
/// What a fix session says its push fixes (key: the PR), kept for the push; and that a push landed and the note's post
/// did not, so the next check posts it.
pub const PUSH_NOTE: &str = "push_note";
pub const PUSH_NOTE_DUE: &str = "push_note_due";
/// A ticket's questions for others (the tickets crate writes them; the cards read the ones that block).
pub const QUESTIONS: &str = "ticket-questions";
/// The note of the head a red required check was run again at (key: the PR).
pub const RERUN: &str = "rerun";
/// The note that the base branch's own checks are red (key: `<repo>:<base>`).
pub const MAIN_RED: &str = "mainred";
/// The notes of a merged PR (the merge writes them, the check and the cards read them): taken off the page, and its
/// branch deleted.
pub const MERGED_GONE: &str = "merged-gone";
pub const BRANCH_DELETED: &str = "branch-deleted";

/// The key of a PR's base branch in the notes: `<repo>:<base>`.
pub fn main_key(pr_key: &str, base: &str) -> String {
    format!("{}:{base}", PrKey::repo_of(pr_key).unwrap_or(pr_key))
}

pub struct Ctx<'a> {
    pub conn: &'a mut Connection,
    pub state_dir: &'a StateDir,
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

impl<'a> Ctx<'a> {
    /// The context of one call: now, and the three global switches of `settings`, the call's one read of them.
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
        }
    }

    /// The context of a step of the check.
    pub fn of(round: &'a mut Round) -> Ctx<'a> {
        Ctx {
            conn: round.conn,
            state_dir: round.state_dir,
            reg: round.registry,
            now: round.now,
            auto_fix: round.auto_fix,
            auto_push: round.auto_push,
            auto_merge: round.auto_merge,
        }
    }

    /// The check as its steps see it: the `repos` it watched, the ones it could not read (`failed`, with why) and the
    /// pictures it read, which `Pictures::found` hands back to a step.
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
            auto_fix: self.auto_fix,
            auto_push: self.auto_push,
            auto_merge: self.auto_merge,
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

    /// The word the page shows for a state id.
    pub fn word(&self, id: &str) -> String {
        self.table()
            .ok()
            .and_then(|table| table.state(id))
            .map_or(id.to_string(), |state| state.word.to_string())
    }

    /// The latest picture of the key with the facts prw keeps: a change asked, fixes staged.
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
        // a finding of the private review is an item: it holds the PR in Fixing like a thread of yours
        picture.findings = picture
            .findings
            .max(ItemRow::open_findings(self, key)?.len() as u32);
        let debating = crate::debate::Debate::of(key).debating(self)?;
        picture.debating = u32::try_from(debating.len()).unwrap_or(u32::MAX);
        picture.debate_unread = debating.iter().any(|(_, unread)| *unread);
        picture.private_head = keep::Keep::on(self.conn)
            .note_get(PRIVATE, key)?
            .unwrap_or_default();
        picture.pass_active = pass_active(self.conn, key)?;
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

    /// The facts of a PR's way to the merge that prw keeps: a red check run again at this head, the base's own checks
    /// red, Auto-merge off, a wait that holds it, a call of its check session that holds it in Your call, whether a refused merge is tried again.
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
            picture.called_for = Fact::noted(self.conn, CALLED_FOR, key, kept.since)?;
        }
        let off = !(self.auto_merge
            && keep::Keep::on(self.conn)
                .switch(key, "auto_merge")?
                .unwrap_or(true));
        picture.hold_merge = off || (picture.approvals > 0 && self.built_on_open(picture)?);
        Ok(())
    }

    /// The PR's base is the branch of another open PR of the same repo: its base merges it, never itself.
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

    /// Whether the fix session took the PR `key` in the stay that began at `since`.
    pub fn fix_took(&self, key: &str, since: i64) -> bool {
        FixOwner::of(self.conn, self.auto_fix)
            .noted(TAKEN, key, since)
            .is_some()
    }

    /// Whether the finding is on a line the PR did not change (Already there): it holds nothing.
    pub fn existing(&self, pr: &str, id: &str) -> bool {
        keep::Keep::on(self.conn)
            .note_get(DETAIL, &format!("{pr}/{id}"))
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .is_some_and(|detail| detail["existing"] == true)
    }

    /// The keys of the merged PRs to read again: a branch is deleted on GitHub after the merge (by hand, or a rule of the
    /// repo), and the Merged list says so only if it is read again. Only a PR on the list within `keep` seconds of now,
    /// whose branch was there at the last read and is not PR Watch's to delete, is worth a call.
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

    /// The key starts a repo's old rows can have: `owner/name#` and `name#`, but never the short name's own. A repo's
    /// old long name (`acme/team-orders#202`, or without the owner `team-orders#202`) is not a row's name any more:
    /// `fold_old_rows` folds each such row into the row under the repo's short name (`orders#202`), so one PR has one
    /// row.
    pub(crate) fn old_prefixes(repo: &Repo) -> Vec<String> {
        let bare = repo.repo.rsplit('/').next().unwrap_or(&repo.repo);
        let mut starts = vec![format!("{}#", repo.repo), format!("{bare}#")];
        starts.dedup();
        starts.retain(|start| *start != format!("{}#", repo.name));
        starts
    }

    /// Fold every row under a watched repo's long name into the short-name row.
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

    /// Take out of each picture the approving notes settled with "not changed", and their count: the approval asks
    /// nothing more, so the note is no open comment and Merge does not wait for it.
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

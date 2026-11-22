//! A PR's whole picture: every fact one check reads, sent as one thing. The latest picture per key is kept, with no
//! list of past facts. More facts are not GitHub's: they are worked out from what prw keeps (`change_asked`,
//! `handed`, `staged_fixes`) or from the outcome of the job that just ended (`reviewed_now`).
use prw_core::keep;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use serde::{Deserialize, Serialize};

use crate::engine::{Ctx, PR};
use crate::fact::Fact;
use crate::outcome::Outcome;
use crate::pr::Pr;
use crate::replaced::Replaced;

/// The states of a review that are a verdict; a comment is none.
const VERDICTS: [&str; 3] = ["APPROVED", "CHANGES_REQUESTED", "DISMISSED"];

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Checks {
    /// Required checks that failed.
    pub failing: u32,
    /// The same, one row each: what the card lists and the Re-run on it presses.
    pub rows: Vec<FailedCheck>,
    /// Required checks that have not finished.
    pub pending: u32,
    /// Optional checks (GitHub does not require them) that failed: shown on the card, never a hold, a fix or a re-run.
    pub optional: Vec<FailedCheck>,
    /// Checks of the head, required or not, that finished well.
    pub passed: u32,
    /// Every check of the head, required or not, but the repo's Stale main (it is never failing, pending or a row either): none means no dot.
    pub total: u32,
}

/// A check that failed: its name, GitHub's page for it and when it ended.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct FailedCheck {
    pub name: String,
    pub url: String,
    pub at: String,
}

impl FailedCheck {
    /// The GitHub Actions run behind the check, when its page is one (`.../actions/runs/<id>/job/<id>`).
    pub fn run(&self) -> Option<&str> {
        let (_, rest) = self.url.split_once("/actions/runs/")?;
        let id = rest.split('/').next()?;
        (!id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())).then_some(id)
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Review {
    pub by: String,
    pub state: String,
    pub head: String,
    /// The review is yours.
    pub mine: bool,
    /// GitHub's page for the review.
    pub url: String,
    /// When it was sent (GitHub's stamp).
    pub at: String,
    /// What its body says when it is the lock of a review pass (`lockline`).
    pub lock: Option<crate::lockline::Lock>,
}

/// A word of someone else on the PR after which your review may be out of date: a comment, a reply, a review with
/// words.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Said {
    pub by: String,
    pub at: String,
    /// "comment", "review" or "reply".
    pub kind: String,
    pub url: String,
}

/// A thread that someone other than you resolved ("someone": GitHub names nobody).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Resolved {
    pub id: String,
    pub by: String,
    /// The thread's first comment: the finding that was resolved.
    pub text: String,
    /// GitHub's page for that first comment.
    pub url: String,
}

/// What the last pass of the PR had read when it began: the head, the time, and which of your threads others had
/// resolved. What comes after it is news.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Mark {
    pub head: String,
    pub at: String,
    pub resolved: Vec<String>,
    /// `resolved` also lists others' threads (a mark from before this fix does not).
    pub others: bool,
}

/// What a pass for news is told: the mark it counts from, the words after it (oldest first) and the threads of yours
/// resolved since.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Told {
    pub since: Mark,
    pub said: Vec<Said>,
    pub resolved: Vec<Resolved>,
}

impl Told {
    /// Who did something, sorted, each once.
    pub fn names(&self) -> Vec<String> {
        let mut who: Vec<String> = self
            .said
            .iter()
            .map(|said| said.by.clone())
            .chain(self.resolved.iter().map(|one| one.by.clone()))
            .collect();
        who.sort();
        who.dedup();
        who
    }
}

/// The repo's own "Stale main" check on a PR's head: `state` is red, pending or green, `text` its description.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct StaleMain {
    pub state: String,
    pub text: String,
    pub at: String,
}

/// One comment of a thread, as the card lists it.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Say {
    pub by: String,
    pub name: String,
    /// The comment is yours.
    pub mine: bool,
    pub text: String,
    pub at: String,
    pub url: String,
    /// GitHub's id of the comment (0 in a picture kept before it was read).
    pub id: u64,
}

impl Say {
    /// The name the comment is shown by.
    pub fn who(&self) -> &str {
        if self.name.is_empty() {
            &self.by
        } else {
            &self.name
        }
    }
}

/// A teammate's thread on your PR: its first comment, and its last three.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Thread {
    pub id: String,
    pub by: String,
    pub name: String,
    pub path: String,
    pub line: u32,
    pub outdated: bool,
    pub body: String,
    pub url: String,
    pub at: String,
    /// The last comment of the thread is yours: the teammate's comment is answered.
    pub answered: bool,
    /// "" for a comment on a line; "conversation" for one in the PR's conversation, "review" for a review's own text.
    pub kind: String,
    /// A review's own text that approves the PR.
    pub approved: bool,
    /// You closed it here and it is no longer counted: marked Done or Not relevant, or your "not changed" reply went up
    /// (`Picture::settle_closed`).
    pub closed: bool,
    /// Your mark on the card (a note read when the card is built, never kept in the picture).
    #[serde(skip)]
    pub marked: String,
    /// The last three comments of the thread, oldest first; none in a picture kept before they were read.
    pub comments: Vec<Say>,
}

impl Thread {
    /// The note of the read (key: `<pr>/<mark>`), written by `prw ack`.
    pub const READ: &'static str = "read";
    /// The note of the mark a word was given at (key: `<pr>/<thread>`).
    pub const SAID_FOR: &'static str = "saidfor";
    /// The word your session gave the comment (`prw settled`): "not changed: <why>".
    pub const UNCHANGED: &'static str = "not changed";
    /// The card's Mark words that close a comment here.
    const CLOSING: [&'static str; 2] = ["done", "not relevant"];

    /// Work for a session: the comment's last word is not ours and you did not close it here.
    pub fn open(&self) -> bool {
        !self.answered && !self.closed
    }

    /// The id of the newest comment of a teammate in the last three (0: none, or ids not read).
    pub fn newest(&self) -> u64 {
        self.comments
            .iter()
            .filter(|say| !say.mine)
            .map(|say| say.id)
            .max()
            .unwrap_or(0)
    }

    /// What a word, a telling and a read hold on: the thread's id with its newest teammate comment (`id@comment`);
    /// the plain id while no comment id is known.
    pub fn mark(&self) -> String {
        match self.newest() {
            0 => self.id.clone(),
            newest => format!("{}@{newest}", self.id),
        }
    }

    /// Whether `id` names this thread: its id, or one of its comments' ids (`103` or `c103`).
    pub fn named(&self, id: &str) -> bool {
        let number = id.strip_prefix('c').unwrap_or(id);
        self.id == id
            || number
                .parse::<u64>()
                .is_ok_and(|n| n != 0 && self.comments.iter().any(|say| say.id == n))
    }

    fn noted(conn: &Connection, kind: &str, key: &str) -> bool {
        keep::Keep::on(conn)
            .note_get(kind, key)
            .is_ok_and(|kept| kept.is_some())
    }

    /// The session has read the thread's newest teammate comment (nothing to read when no comment id is known).
    pub fn is_read(&self, conn: &Connection, key: &str) -> bool {
        self.newest() == 0 || Self::noted(conn, Self::READ, &format!("{key}/{}", self.mark()))
    }

    /// A word of the session covers the thread: given, and given at the thread's mark.
    pub fn said_holds(&self, conn: &Connection, key: &str) -> bool {
        let note = format!("{key}/{}", self.id);
        if !Self::noted(conn, "said", &note) {
            return false;
        }
        match keep::Keep::on(conn).note_get(Self::SAID_FOR, &note) {
            Ok(Some(mark)) => mark == self.mark(),
            Ok(None) => self.mark() == self.id,
            Err(_) => false,
        }
    }

    /// The session gives the thread a word now: it covers what the thread holds now.
    pub fn keep_said_for(&self, conn: &mut Connection, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(Self::SAID_FOR, &format!("{key}/{}", self.id), &self.mark())
    }

    /// The refusal of a reply on a comment nobody has read.
    pub fn unread(&self) -> String {
        let newest = self.newest();
        let last = self.comments.iter().find(|say| say.id == newest);
        format!(
            "{} commented at {} and you have not read it: run `prw open`, then `prw ack` for {}",
            last.map_or("a teammate", Say::who),
            last.map_or("", |say| say.at.as_str()),
            self.id
        )
    }

    /// Your "not changed" word on the thread still holds and its reply went up.
    fn answered_no(&self, conn: &Connection, key: &str) -> bool {
        keep::Keep::on(conn)
            .note_get("said", &format!("{key}/{}", self.id))
            .ok()
            .flatten()
            .is_some_and(|word| word.starts_with(Self::UNCHANGED))
            && self.said_holds(conn, key)
            && keep::Replies::on(conn)
                .last(key, &self.id)
                .ok()
                .flatten()
                .is_some_and(|(_, posted)| posted)
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Picture {
    pub key: String,
    pub author: String,
    /// The PR is yours (you are its author).
    pub mine: bool,
    /// Lines added and deleted.
    pub size: u32,
    /// Your review is requested.
    pub review_requested: bool,
    pub merged: bool,
    pub closed: bool,
    pub draft: bool,
    pub head: String,
    pub base: String,
    /// The repo's default branch as the last check read it ("": not read yet).
    pub main: String,
    pub title: String,
    /// When the PR was opened, as GitHub gives it ("": not read).
    pub created_at: String,
    /// When GitHub last saw activity on the PR, as it gives it ("": not read); the page lists your PRs by it.
    pub updated_at: String,
    /// The description, as GitHub gives it.
    pub description: String,
    /// The head branch's name.
    pub branch: String,
    /// Who merged it (a login; "" while open or when GitHub does not say).
    pub merged_by: String,
    /// The merge commit's full sha ("" while open or not read).
    pub merge_commit: String,
    /// When GitHub says it merged ("" while open).
    pub merged_at: String,
    /// The head branch lives in another repo (a fork).
    pub fork: bool,
    /// The head branch is still on GitHub (it is gone once deleted).
    pub branch_there: bool,
    pub behind_main: bool,
    pub conflicts: bool,
    pub checks: Checks,
    pub reviews: Vec<Review>,
    /// Open findings: threads you started that are not resolved.
    pub findings: u32,
    /// Those of them nobody has answered: your comment is the last in the thread.
    pub unanswered: u32,
    /// Open comments of teammates.
    pub teammate_comments: u32,
    /// Those open comments, one thread each.
    pub threads: Vec<Thread>,
    /// The teammates' threads GitHub has resolved: the card shows them muted and nothing waits on them.
    pub resolved_threads: Vec<Thread>,
    pub approvals: u32,
    /// The people and teams GitHub asked to review (a bot is nobody).
    pub requested: Vec<String>,
    /// Why the merge waits, one word each (a review requested, a ticket not ready).
    pub waits: Vec<String>,
    pub ticket: String,
    /// How many commits the PR has (0: not read).
    pub commits: u32,
    /// Others' latest words, and the threads of yours they resolved: the raw facts of `news`.
    pub said: Vec<Said>,
    pub resolved: Vec<Resolved>,
    /// The threads others opened that someone other than you resolved.
    pub others_resolved: Vec<Resolved>,
    /// Your comments that carry a short pass's marker (REST id, marker line): what the pass left, found by its words.
    pub kept_comments: Vec<(String, String)>,
    /// Why GitHub refused to hide an old note of PR Watch at the last read, one line each; the reviews crate records them.
    pub hide_refused: Vec<String>,
    /// The page of the review that asks for changes (the latest of those still open); "" when none does.
    pub changes_url: String,
    pub stale_main: Option<StaleMain>,
    /// GitHub's merge state (`BLOCKED` when a rule of the repo holds the merge).
    pub merge_state: String,
    /// While GitHub blocks the merge: the checks other open PRs into the same base ran that this one never ran.
    pub missing_checks: Vec<String>,
    /// Your own PR: how many of its base's commits the branch lacks (0: none or not read), where it left the base
    /// (short sha), the base's head compared with, and the open PR whose branch the base is (0: none).
    pub behind_by: u32,
    pub forked: String,
    pub tip: String,
    pub base_pr: u64,
    /// The ticket's status in Jira.
    pub ticket_status: String,
    /// GitHub has not worked out yet whether the PR conflicts with its base (`mergeable` UNKNOWN or missing).
    pub unsure: bool,
    /// A change you asked for in a chat is open (kept by prw until its owner's done).
    #[serde(skip)]
    pub change_asked: bool,
    /// Changes the ticket's session handed the fix session that are not made yet (open items of kind change).
    #[serde(skip)]
    pub handed: u32,
    /// Fixes are staged and wait for their push (an item of the PR is staged).
    #[serde(skip)]
    pub staged_fixes: bool,
    /// The private review has not read the staged fixes yet: they are pushed (or wait for you) once it did.
    #[serde(skip)]
    pub staged_unread: bool,
    /// Findings of the private review that are in Debating: your session answered, the review has not settled them.
    #[serde(skip)]
    pub debating: u32,
    /// Your session answered a finding and the private review has not read the answer yet.
    #[serde(skip)]
    pub debate_unread: bool,
    /// Auto-push is off for this PR (its card's switch or the global one): staged fixes wait for you.
    #[serde(skip)]
    pub hold_push: bool,
    /// The PR is in Your call by its check session's call alone.
    #[serde(skip)]
    pub check_called: bool,
    /// The first fact of the check before the one this picture is of (a conflict or Behind main needs it on two checks
    /// in a row). A read outside a check is of the last check's picture; `settle` sets it for the check itself.
    #[serde(skip)]
    pub last_fact: Option<Fact>,
    /// The fact the app sent the PR to Your call for, by its own read (None: a session's call, or a refused push).
    #[serde(skip)]
    pub called_for: Option<Fact>,
    /// A merge GitHub refused is tried again at this head: fewer than two refusals here.
    #[serde(skip)]
    pub retry_merge: bool,
    /// A required check is red and has not been run again at this head yet.
    #[serde(skip)]
    pub rerun_due: bool,
    /// The base branch's own checks are red: the PR is not blamed for its red check.
    #[serde(skip)]
    pub main_red: bool,
    /// Auto-merge is off for this PR (its card's switch, the global one, or it is built on another open PR).
    #[serde(skip)]
    pub hold_merge: bool,
    /// Its story or another PR of its ticket waits for someone: why the merge is held, in the card's words.
    #[serde(skip)]
    pub held: Option<String>,
    /// A job just ended and says whether the head is reviewed now.
    #[serde(skip)]
    pub reviewed_now: Option<bool>,
    /// The head the private review of your own PR read last (nothing of it is on GitHub).
    #[serde(skip)]
    pub private_head: String,
    /// A review pass of the PR is queued, running or paused (a teammate's PR is In review only while it is).
    #[serde(skip)]
    pub pass_active: bool,
    /// The head a review pass of yours ended on, whether or not it posted to GitHub.
    #[serde(skip)]
    pub ended_head: String,
    /// What the last pass of this head had read when it began (empty: none, or of another head).
    #[serde(skip)]
    pub marked: Mark,
}

impl Picture {
    /// The repo's Stale main check is red on the head; pending, green or none is not.
    pub fn stale_main_red(&self) -> bool {
        self.stale_main
            .as_ref()
            .is_some_and(|stale| stale.state == "red")
    }

    /// Whether a fix of this PR is staged for the push: the one rule, read by the engine and the card.
    pub fn fix_staged(conn: &Connection, key: &str) -> Result<bool, Failure> {
        Ok(keep::Keep::on(conn).items_in(key, "staged")? > 0
            || keep::Keep::on(conn).staged(key)?.is_some())
    }

    /// A teammate's comment you closed here: GitHub cannot resolve a review's own text, so the card's Mark (Done or Not
    /// relevant) and your "not changed" reply, once it is posted, take it out of the open comments and their count.
    /// Read each thread's mark and close the open ones you closed (open again when the mark is taken off), keeping the
    /// count of open comments right. Run again it changes nothing.
    pub fn settle_closed(&mut self, conn: &Connection) {
        let key = self.key.clone();
        let mut open = i64::from(self.teammate_comments);
        for thread in &mut self.threads {
            thread.marked = keep::Keep::on(conn)
                .note_get("mark", &format!("{key}/{}", thread.id))
                .ok()
                .flatten()
                .unwrap_or_default();
            if thread.answered {
                continue;
            }
            let closed =
                Thread::CLOSING.contains(&thread.marked.as_str()) || thread.answered_no(conn, &key);
            open += i64::from(thread.closed) - i64::from(closed);
            thread.closed = closed;
        }
        self.teammate_comments = u32::try_from(open.max(0)).unwrap_or(0);
    }

    /// Whether the PR kept under `key` is yours: no picture counts as yours, as `Ctx::picture` does.
    pub fn is_mine_at(conn: &prw_core::store::Connection, key: &str) -> bool {
        Self::kept(conn, key).is_none_or(|picture| picture.mine)
    }

    /// The picture kept for a key.
    pub fn kept(conn: &prw_core::store::Connection, key: &str) -> Option<Picture> {
        prw_core::keep::Keep::on(conn)
            .picture(crate::engine::PR, key)
            .ok()
            .flatten()
            .and_then(|facts| serde_json::from_str(&facts).ok())
    }

    /// The PR's head is what was just pushed: the kept picture says so until the next check reads GitHub. A rebase's push
    /// (`level`) also leaves the PR level with its base, so a review that ends before then does not send it back to
    /// Behind main. The conflict and the merge state GitHub reported were the old head's: after it they are unknown.
    pub fn moved(ctx: &mut Ctx, key: &str, head: &str, level: bool) -> Result<(), Failure> {
        let Some(facts) = keep::Keep::on(ctx.conn).picture(PR, key)? else {
            return Ok(());
        };
        let Ok(mut picture) = serde_json::from_str::<Picture>(&facts) else {
            return Ok(());
        };
        if picture.head != head {
            Replaced::of(key).keep(ctx, &picture.head)?;
        }
        picture.head = head.into();
        if level {
            picture.behind_main = false;
            picture.conflicts = false;
            picture.merge_state.clear();
        }
        let at = keep::Keep::on(ctx.conn)
            .picture_at(PR, key)?
            .unwrap_or(ctx.now);
        let kept = serde_json::to_string(&picture).unwrap_or(facts);
        keep::Keep::on(ctx.conn).put_picture(PR, key, at, &kept)
    }

    /// Marks the kept picture as no longer a draft until the next check reads GitHub.
    pub fn clear_draft(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        let Some(facts) = keep::Keep::on(ctx.conn).picture(PR, key)? else {
            return Ok(());
        };
        let Ok(mut picture) = serde_json::from_str::<Picture>(&facts) else {
            return Ok(());
        };
        if !picture.draft {
            return Ok(());
        }
        picture.draft = false;
        let at = keep::Keep::on(ctx.conn)
            .picture_at(PR, key)?
            .unwrap_or(ctx.now);
        let kept = serde_json::to_string(&picture).unwrap_or(facts);
        keep::Keep::on(ctx.conn).put_picture(PR, key, at, &kept)
    }

    /// The card's own label of a teammate's thread: c1, c2, … in the order they are listed (what the page calls it).
    pub fn label(&self, thread_id: &str) -> String {
        let at = self
            .threads
            .iter()
            .position(|thread| thread.id == thread_id);
        format!("c{}", at.map_or(0, |n| n + 1))
    }

    /// The head has your review (on GitHub, the private one of your own PR, or a pass that ended on it) and nothing
    /// came after it (`news`), or the job that just ended says it does.
    pub fn reviewed(&self) -> bool {
        self.reviewed_now.unwrap_or_else(|| {
            (self
                .reviews
                .iter()
                .any(|review| review.mine && review.head == self.head)
                || (!self.head.is_empty()
                    && (self.private_head == self.head || self.ended_head == self.head)))
                && self.news().is_empty()
        })
    }

    /// The mark news counts from: the last pass's, else your last review of this head.
    pub fn since(&self) -> Mark {
        if !self.marked.at.is_empty() {
            return self.marked.clone();
        }
        Mark {
            head: self.head.clone(),
            at: self
                .reviews
                .iter()
                .filter(|review| review.mine && review.head == self.head)
                .map(|review| review.at.as_str())
                .max()
                .unwrap_or("")
                .to_string(),
            resolved: Vec::new(),
            others: false,
        }
    }

    /// `kept`, a mark a pass left; a note with no time (one from before marks held names) counts from `since()`.
    pub fn counted_from(&self, kept: Mark) -> Mark {
        if kept.at.is_empty() {
            self.since()
        } else {
            kept
        }
    }

    /// The words and resolved threads after `since`, which a review from then could not have read (empty without a time).
    pub fn told_since(&self, since: &Mark) -> Told {
        let mut told = Told {
            since: since.clone(),
            ..Told::default()
        };
        if self.mine || since.at.is_empty() {
            return told;
        }
        told.said = self
            .said
            .iter()
            .filter(|said| said.at > since.at)
            .cloned()
            .collect();
        told.said.sort_by(|a, b| a.at.cmp(&b.at));
        told.resolved = self
            .resolved
            .iter()
            .chain(self.others_resolved.iter().filter(|_| since.others))
            .filter(|one| !since.resolved.contains(&one.id))
            .cloned()
            .collect();
        told
    }

    /// What is new on another's PR since the last pass began (else since your last review of its head).
    pub fn told(&self) -> Told {
        self.told_since(&self.since())
    }

    /// Who did something on another's PR after the last pass began (else after your last review there), which it
    /// could not have read: a word, or a thread resolved that the pass did not find resolved. A word that
    /// lands while a pass runs is news after it (DECISIONS 2026-10-22). Sorted, each once. Your own PR has none: its
    /// teammates' words are its comments.
    pub fn news(&self) -> Vec<String> {
        self.told().names()
    }

    /// Your last verdict on the PR (an approval, a change request or a dismissal) and the head it was given at.
    pub fn my_verdict(&self) -> Option<&Review> {
        self.reviews
            .iter()
            .rfind(|review| review.mine && VERDICTS.contains(&review.state.as_str()))
    }

    /// GitHub counts your approval at this head.
    pub fn approved_by_me(&self) -> bool {
        self.my_verdict()
            .is_some_and(|review| review.state == "APPROVED" && review.head == self.head)
    }

    /// Your change request stands: an approval of yours would lift it.
    pub fn asks_changes_by_me(&self) -> bool {
        self.my_verdict()
            .is_some_and(|review| review.state == "CHANGES_REQUESTED")
    }

    /// Its base is the repo's default branch. A PR into any other branch is never merged; with the default branch not
    /// read yet, nothing is known and nothing merges.
    pub fn into_main(&self) -> bool {
        !self.main.is_empty() && self.base == self.main
    }

    /// Approved, every required check green, nothing else it waits for, and no change asked is open.
    pub fn ready_to_merge(&self) -> bool {
        self.into_main()
            && self.approvals > 0
            && self.checks.failing == 0
            && self.checks.pending == 0
            && self.waits.is_empty()
            && self.held.is_none()
            && !self.change_asked
            && self.debating == 0
    }

    /// Whether the priority picks Fixing: findings, teammates' comments or a handed change are left to fix.
    pub fn needs_fix(&self) -> bool {
        self.pick() == Pr::Fixing
    }

    /// Whether the pick rests on GitHub's answer: false while GitHub has not answered on conflicts, unless a fact above
    /// that answer decides (merged, closed, another's PR, staged fixes). `conflicts` is not one: while `unsure` it is
    /// the last read's, kept for what shows it, so it is no answer.
    pub fn sure(&self) -> bool {
        !self.unsure || self.merged || self.closed || !self.mine || self.staged_fixes
    }

    /// The state of the highest thing to do, with GitHub's answer on conflicts taken as known (`Fact::known`).
    pub fn pick(&self) -> Pr {
        Fact::known(self).state()
    }

    /// The picture as the job that just ended leaves it: a rebase leaves the PR level with main, a push leaves a new
    /// head.
    pub(crate) fn after(&self, done: Outcome) -> Picture {
        let mut p = self.clone();
        match done {
            Outcome::ReviewFindings => {
                p.findings = p.findings.max(1);
                p.reviewed_now = Some(true);
            }
            Outcome::ReviewNothing => p.reviewed_now = Some(true),
            Outcome::FixStaged | Outcome::CheckFixStaged | Outcome::BuildStaged => {
                p.staged_fixes = true;
            }
            Outcome::Pushed => {
                // The push carried the fixes: the review reads the new head. Unless the push already moved the private
                // review to it (a rebase that changed no patch): nothing was fixed, so what the review left open stays.
                p.staged_fixes = false;
                if p.head.is_empty() || p.private_head != p.head {
                    p.findings = 0;
                    p.teammate_comments = 0;
                    p.handed = 0;
                    p.reviewed_now = Some(false);
                } else {
                    p.reviewed_now = None;
                }
            }
            Outcome::LeaseLost => {
                p.staged_fixes = false;
                p.reviewed_now = Some(false);
            }
            Outcome::RebaseLeaseLost | Outcome::ConflictLeaseLost => p.reviewed_now = Some(false),
            // the facts say whether the new head is reviewed: it is when a rebase that changed no patch moved the
            // private review to it, or when the head did not move and was reviewed already
            Outcome::Rebased => {
                p.conflicts = false;
                p.behind_main = false;
                p.reviewed_now = None;
            }
            Outcome::Solved => {
                p.conflicts = false;
                p.behind_main = false;
                p.reviewed_now = Some(false);
            }
            Outcome::PushRefused
            | Outcome::FixNothing
            | Outcome::FixYourCall
            | Outcome::RebaseConflict
            | Outcome::RebaseYourCall
            | Outcome::ConflictYourCall
            | Outcome::CheckTold
            | Outcome::Merged
            | Outcome::MergeRefused
            | Outcome::BuildYourCall => {}
        }
        p
    }
}

#[cfg(test)]
#[path = "tests/picture.rs"]
pub(crate) mod tests;

//! A PR's whole picture: every fact one check reads, sent as one thing. The latest picture per key is kept, with no
//! list of past facts. More facts are not GitHub's: they are worked out from what prw keeps (`change_asked`,
//! `handed`, `staged_fixes`) or from the outcome of the job that just ended (`reviewed_now`).
use serde::{Deserialize, Serialize};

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
    /// Every check of the head, required or not, but the repo's Stale main (it is never failing, pending or a row either): none means no dot.
    pub total: u32,
}

/// A required check that failed: its name, GitHub's page for it and when it ended.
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

/// A person's latest word on the PR after which your review may be out of date: a comment, a reply, a review with
/// words.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Said {
    pub by: String,
    pub at: String,
}

/// A thread of yours that someone other than you resolved ("someone": GitHub names nobody).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Resolved {
    pub id: String,
    pub by: String,
    /// The thread's first comment: the finding that was resolved.
    pub text: String,
}

/// What the last pass of the PR had read when it began: the head, the time, and which of your threads others had
/// resolved. What comes after it is news.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Mark {
    pub head: String,
    pub at: String,
    pub resolved: Vec<String>,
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
    /// (`closed::settle`).
    pub closed: bool,
    /// Your mark on the card (a note read when the card is built, never kept in the picture).
    #[serde(skip)]
    pub marked: String,
    /// The last three comments of the thread, oldest first; none in a picture kept before they were read.
    pub comments: Vec<Say>,
}

impl Thread {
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
    /// Whether the PR kept under `key` is yours: no picture counts as yours, as `Ctx::picture` does.
    pub fn is_mine_at(conn: &prw_core::store::Connection, key: &str) -> bool {
        prw_core::keep::picture(conn, crate::engine::PR, key)
            .ok()
            .flatten()
            .and_then(|facts| serde_json::from_str::<Picture>(&facts).ok())
            .is_none_or(|picture| picture.mine)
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

    /// Who did something on another's PR after your review of its head, which the review could not have read: a word
    /// after the last pass began (else after your last review there), or a thread of yours resolved that the pass did
    /// not find resolved. Sorted, each once. Your own PR has none: its teammates' words are its comments.
    pub fn news(&self) -> Vec<String> {
        if self.mine {
            return Vec::new();
        }
        let since = if self.marked.at.is_empty() {
            self.reviews
                .iter()
                .filter(|review| review.mine && review.head == self.head)
                .map(|review| review.at.as_str())
                .max()
                .unwrap_or("")
        } else {
            self.marked.at.as_str()
        };
        if since.is_empty() {
            return Vec::new();
        }
        let mut who: Vec<String> = self
            .said
            .iter()
            .filter(|said| said.at.as_str() > since)
            .map(|said| said.by.clone())
            .chain(
                self.resolved
                    .iter()
                    .filter(|one| !self.marked.resolved.contains(&one.id))
                    .map(|one| one.by.clone()),
            )
            .collect();
        who.sort();
        who.dedup();
        who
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_names_the_newest_teammate_comment() {
        let say = |id, mine| Say {
            id,
            mine,
            ..Say::default()
        };
        let mut thread = Thread {
            id: "t-1".into(),
            ..Thread::default()
        };
        assert_eq!(thread.mark(), "t-1");
        thread.comments = vec![say(101, false), say(103, false), say(104, true)];
        assert_eq!(thread.mark(), "t-1@103");
        assert!(thread.named("t-1") && thread.named("103") && thread.named("c101"));
        assert!(!thread.named("999") && !thread.named("0"));
    }

    fn reviewed_at_nine() -> Picture {
        Picture {
            head: "h1".into(),
            reviews: vec![Review {
                mine: true,
                head: "h1".into(),
                at: "2026-11-02T09:00:00Z".into(),
                ..Review::default()
            }],
            ..Picture::default()
        }
    }

    fn said(by: &str, at: &str) -> Said {
        Said {
            by: by.into(),
            at: at.into(),
        }
    }

    #[test]
    fn a_word_after_your_review_is_news_and_one_before_it_is_not() {
        let mut picture = reviewed_at_nine();
        picture.said = vec![
            said("eve", "2026-11-02T08:59:00Z"),
            said("bob", "2026-11-02T09:30:00Z"),
        ];
        assert_eq!(picture.news(), ["bob"]);
        assert!(!picture.reviewed());
        picture.said = vec![said("eve", "2026-11-02T08:59:00Z")];
        assert!(picture.news().is_empty());
        assert!(picture.reviewed());
    }

    #[test]
    fn the_pass_that_began_moves_the_line_and_lists_the_threads_it_found_resolved() {
        let mut picture = reviewed_at_nine();
        picture.said = vec![said("eve", "2026-11-02T09:30:00Z")];
        picture.resolved = vec![
            Resolved {
                id: "a".into(),
                by: "eve".into(),
                ..Default::default()
            },
            Resolved {
                id: "b".into(),
                by: "bob".into(),
                ..Default::default()
            },
        ];
        picture.marked = Mark {
            head: "h1".into(),
            at: "2026-11-02T10:00:00Z".into(),
            resolved: vec!["a".into()],
        };
        assert_eq!(
            picture.news(),
            ["bob"],
            "a is listed by the mark, eve's word is older than it"
        );
    }

    #[test]
    fn your_own_pr_and_a_head_never_reviewed_have_no_news() {
        let mut picture = reviewed_at_nine();
        picture.said = vec![said("eve", "2026-11-02T09:30:00Z")];
        picture.mine = true;
        assert!(picture.news().is_empty());
        picture.mine = false;
        picture.reviews.clear();
        assert!(picture.news().is_empty());
    }
}

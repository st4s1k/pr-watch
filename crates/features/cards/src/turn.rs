//! Whose turn a PR of someone else is, as the page's bands read it: `reviewing` (a pass runs or is paused), `queued`
//! (it waits for a worker), `ready` (a pass found nothing outstanding and left the approval to you), `me` (it waits for
//! your review), `author`, `done` (a draft, held, or settled: approved on GitHub, or a Comments-only pass left nothing open) or `skipped`
//! (a rule leaves the author out: Not reviewed). The state says the last four; the review's note the rest.
//! A teammate's PR moves to Quiet by hand (Held by you) and stays there until you bring it back (`quiet_by_hand`).
//! What waits for you reads as the old app read it (`waiting_for_review` of dashboard/server.py): a PR no pass of yours
//! has ended on is "New PR by <name>", a push after the last pass "<name> pushed new commits", words after it
//! "<names> replied". The old app kept a mark per PR for that; here the mark is the pass's end (`pass-ended`, `pass-mark`).
use prw_pr::lockline::Lock;
use prw_pr::pr::Pr;

use crate::read::Card;
use crate::reviewed::Reviewed;

impl Card {
    /// The lock of a review pass standing on the PR: a change request of yours whose body is the pass's own line.
    pub fn lock(&self) -> Option<&Lock> {
        self.pic
            .reviews
            .iter()
            .rfind(|review| {
                review.mine && review.state == "CHANGES_REQUESTED" && review.lock.is_some()
            })
            .and_then(|review| review.lock.as_ref())
    }

    /// What is new on a PR of someone else since your last pass, in the card's words; none when nothing is.
    fn news(&self) -> Option<String> {
        let pic = &self.pic;
        if pic.mine
            || pic.draft
            || self.level == "none"
            || self.lock().is_some()
            || !self.state.takes_a_review()
        {
            return None;
        }
        let who = |login: &str| {
            if login == pic.author {
                self.author_name.clone()
            } else {
                login.to_string()
            }
        };
        if self.pass_head.is_empty() && self.reviewed_at.is_empty() {
            return Some(format!("New PR by {}", self.author_name));
        }
        if !self.pass_head.is_empty() && self.pass_head != pic.head {
            return Some(format!("{} pushed new commits", self.author_name));
        }
        let replied: Vec<String> = pic.news().iter().map(|login| who(login)).collect();
        (!replied.is_empty()).then(|| format!("{} replied", replied.join(", ")))
    }

    /// Why a PR of someone else is settled (Quiet) though nothing is new: the author owes nothing, and you approved or a
    /// Comments-only pass left nothing open. The words are the card's. None for your own PR or while the author owes something.
    fn settled(&self) -> Option<&'static str> {
        let pic = &self.pic;
        let red = pic
            .stale_main
            .as_ref()
            .is_some_and(|stale| stale.state == "red");
        if pic.mine
            || pic.checks.failing > 0
            || pic.conflicts
            || !pic.changes_url.is_empty()
            || pic.findings > 0
            || red
        {
            None
        } else if pic.approvals > 0 {
            Some("Approved")
        } else if self.level == "comments" && !pic.head.is_empty() && self.pass_head == pic.head {
            Some("Reviewed · comments only · nothing open")
        } else {
            None
        }
    }

    /// The turn the PR's state says: `skipped` (a rule leaves it out), `me`, `author` or `done`.
    pub fn base(&self) -> &'static str {
        match self.state {
            _ if self.level == "none" => "skipped",
            Pr::InReview => "me",
            Pr::Draft | Pr::Held => "done",
            _ if self.news().is_some() => "me",
            _ if self.settled().is_some() => "done",
            _ => "author",
        }
    }

    /// The turn the page draws the card under.
    pub fn turn(&self) -> &'static str {
        let base = self.base();
        if base == "skipped" || self.state.is_set_aside() {
            base
        } else if self.review["background"]["phase"] == "reviewing" || self.lock().is_some() {
            "reviewing"
        } else if !self.review["queued"].is_null() {
            "queued"
        } else if base != "done"
            && self
                .offered
                .as_deref()
                .is_some_and(|head| head == self.pic.head)
        {
            "ready"
        } else {
            base
        }
    }

    /// The line of a pass that runs on the PR.
    fn reviewing_line(&self) -> String {
        self.lock()
            .map_or_else(|| "Reviewing now".into(), Lock::line)
    }

    /// The card's one sentence for its `turn`.
    pub fn reason(&self, turn: &str) -> String {
        let who = if self.pic.author.is_empty() {
            "the author"
        } else {
            self.author_name.as_str()
        };
        match turn {
            "reviewing" => self.reviewing_line(),
            "skipped"
                if self.review["background"]["phase"] == "reviewing" || self.lock().is_some() =>
            {
                self.reviewing_line()
            }
            "skipped" => match self.level_why.as_str() {
                "" => "Not reviewed (global)".into(),
                why => format!("Not reviewed ({why})"),
            },
            "ready" => format!(
                "Reviewed at {}: nothing outstanding, ready for your approval",
                self.pic.head.get(..7).unwrap_or(&self.pic.head)
            ),
            "queued" if self.base() == "me" && self.review["queued"]["waitsForWorker"] == true => {
                self.news()
                    .unwrap_or_else(|| format!("Waits for a free worker · {who}"))
            }
            "queued" | "me" if self.base() == "me" => self
                .news()
                .unwrap_or_else(|| format!("Needs your review · {who}")),
            "done" if self.state == Pr::Held => "Held by you".into(),
            "done" if self.state.is_set_aside() => self.word.clone(),
            "done" => self
                .settled()
                .map_or_else(|| self.word.clone(), str::to_string),
            _ => self.say(),
        }
    }

    /// The move by hand the card offers: `back` (a Held PR returns to Your turn) or `move` (a teammate's PR in Your
    /// turn, Ready or Author's turn goes to Quiet); none otherwise.
    pub fn quiet_by_hand(&self) -> Option<&'static str> {
        if self.state == Pr::Held {
            return Some("back");
        }
        matches!(self.turn(), "me" | "ready" | "author").then_some("move")
    }

    /// The ten-state map's state of the card: its band, named as the map names it. Merged and Closed come first.
    pub fn stage(&self) -> Reviewed {
        if self.pic.merged {
            return Reviewed::Merged;
        }
        if self.pic.closed {
            return Reviewed::Closed;
        }
        match self.turn() {
            "reviewing" => Reviewed::ReviewingNow,
            "queued" => Reviewed::Queued,
            "ready" => Reviewed::Ready,
            "me" => Reviewed::YourTurn,
            "author" => Reviewed::AuthorsTurn,
            "skipped" => Reviewed::NotReviewed,
            _ if self.state == Pr::Draft => Reviewed::Draft,
            _ if self.pic.approvals > 0 => Reviewed::Approved,
            _ => Reviewed::Quiet,
        }
    }
}

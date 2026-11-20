//! Whose turn a PR of someone else is, as the page's bands read it: `reviewing` (a pass runs or is paused), `queued`
//! (it waits for a worker), `ready` (a pass found nothing outstanding and left the approval to you, and Stale main is not red), `me` (it waits for
//! your review), `author`, `done` (a draft, held, or settled: approved on GitHub, or a Comments-only pass left nothing open) or `skipped`
//! (a rule leaves the author out: Not reviewed). The state says the last four; the review's note the rest.
//! A teammate's PR moves to Quiet by hand (Quiet by you) and stays there until you bring it back (`quiet_by_hand`).
//! What waits for you reads as the old app read it (`waiting_for_review` of dashboard/server.py): a PR no pass of yours
//! has ended on is "New PR by <name>", a push after the last pass "<name> pushed new commits", words after it
//! "<names> replied". The old app kept a mark per PR for that; here the mark is the pass's end (`pass-ended`, `pass-mark`).
use prw_pr::lockline::Lock;
use prw_pr::pr::Pr;

use crate::card::Card;
use crate::reviewed::Reviewed;

/// The turn of one card.
pub(crate) struct Turn<'a> {
    card: &'a Card,
}

impl<'a> Turn<'a> {
    pub(crate) fn new(card: &'a Card) -> Self {
        Self { card }
    }

    /// The lock of a review pass standing on the PR: a change request of yours whose body is the pass's own line.
    /// None when a pass of this Mac ended after the card's GitHub data was read: that data's lock is the ended pass's.
    pub(crate) fn lock(&self) -> Option<&'a Lock> {
        if self.card.review.ended_after(self.card.read_at) {
            return None;
        }
        self.card
            .pic
            .reviews
            .iter()
            .rfind(|review| {
                review.mine && review.state == "CHANGES_REQUESTED" && review.lock.is_some()
            })
            .and_then(|review| review.lock.as_ref())
    }

    /// What is new on a PR of someone else since your last pass, in the card's words; none when nothing is.
    fn news(&self) -> Option<String> {
        let card = self.card;
        let pic = &card.pic;
        if pic.mine
            || pic.draft
            || card.level == "none"
            || self.lock().is_some()
            || !card.state.takes_a_review()
        {
            return None;
        }
        let who = |login: &str| {
            if login == pic.author {
                card.author_name.clone()
            } else {
                login.to_string()
            }
        };
        let review = &card.review;
        if review.pass_head.is_empty() && review.reviewed_at.is_empty() {
            return Some(format!("New PR by {}", card.author_name));
        }
        if !review.pass_head.is_empty() && review.pass_head != pic.head {
            return Some(format!("{} pushed new commits", card.author_name));
        }
        let replied: Vec<String> = pic.news().iter().map(|login| who(login)).collect();
        (!replied.is_empty()).then(|| format!("{} replied", replied.join(", ")))
    }

    /// Why a PR of someone else is settled (Quiet) though nothing is new: the author owes nothing, and you approved or a
    /// Comments-only pass left nothing open. The words are the card's. None for your own PR or while the author owes something.
    fn settled(&self) -> Option<&'static str> {
        let card = self.card;
        let pic = &card.pic;
        if pic.mine
            || pic.checks.failing > 0
            || pic.conflicts
            || !pic.changes_url.is_empty()
            || pic.findings > 0
            || pic.stale_main_red()
        {
            None
        } else if pic.approvals > 0 {
            Some("Approved")
        } else if card.level == "comments"
            && !pic.head.is_empty()
            && card.review.pass_head == pic.head
        {
            Some("Reviewed · comments only · nothing open")
        } else {
            None
        }
    }

    /// The turn the PR's state says: `skipped` (a rule leaves it out), `me`, `author` or `done`.
    pub(crate) fn base(&self) -> &'static str {
        match self.card.state {
            _ if self.card.level == "none" => "skipped",
            Pr::InReview => "me",
            Pr::Draft | Pr::Held => "done",
            _ if self.news().is_some() => "me",
            _ if self.settled().is_some() => "done",
            _ => "author",
        }
    }

    /// The turn the page draws the card under.
    pub(crate) fn word(&self) -> &'static str {
        let base = self.base();
        let card = self.card;
        if base == "skipped" || card.state.is_set_aside() {
            base
        } else if self.reviewing() {
            "reviewing"
        } else if card.review.queued() {
            "queued"
        } else if base != "done" && card.review.offered_on(&card.pic.head) {
            // The branch must change first, so approving now is wasted (DECISIONS, 2026-11-19).
            if card.pic.stale_main_red() {
                "author"
            } else {
                "ready"
            }
        } else {
            base
        }
    }

    /// A pass runs on the PR: this Mac's, or the lock of another on GitHub.
    fn reviewing(&self) -> bool {
        self.card.review.running() || self.lock().is_some()
    }

    /// The line of a pass that runs on the PR.
    fn reviewing_line(&self) -> String {
        self.lock()
            .map_or_else(|| "Reviewing now".into(), Lock::line)
    }

    /// The card's one sentence for its `turn`.
    pub(crate) fn reason(&self, turn: &str) -> String {
        let card = self.card;
        let who = if card.pic.author.is_empty() {
            "the author"
        } else {
            card.author_name.as_str()
        };
        match turn {
            "reviewing" => self.reviewing_line(),
            "skipped" if self.reviewing() => self.reviewing_line(),
            "skipped" => match card.level_why.as_str() {
                "" => "Not reviewed (global)".into(),
                why => format!("Not reviewed ({why})"),
            },
            "ready" => format!(
                "Reviewed at {}: nothing outstanding, ready for your approval",
                card.pic.head.get(..7).unwrap_or(&card.pic.head)
            ),
            "queued"
                if self.base() == "me" && card.review.note["queued"]["waitsForWorker"] == true =>
            {
                self.news()
                    .unwrap_or_else(|| format!("Waits for a free worker · {who}"))
            }
            "queued" | "me" if self.base() == "me" => self
                .news()
                .unwrap_or_else(|| format!("Needs your review · {who}")),
            "done" if card.state == Pr::Held => "Quiet by you".into(),
            "done" if card.state.is_set_aside() => card.word.clone(),
            "done" => self
                .settled()
                .map_or_else(|| card.word.clone(), str::to_string),
            "author"
                if card.pic.stale_main_red()
                    && card.pic.checks.failing == 0
                    && !card.pic.conflicts =>
            {
                "Author must update the branch".into()
            }
            _ => card.say(),
        }
    }

    /// The move by hand the card offers: `back` (a Held PR returns to Your turn) or `move` (a teammate's PR in Your
    /// turn, Ready or Author's turn goes to Quiet); none otherwise.
    pub(crate) fn quiet_by_hand(&self) -> Option<&'static str> {
        if self.card.state == Pr::Held {
            return Some("back");
        }
        matches!(self.word(), "me" | "ready" | "author").then_some("move")
    }

    /// The ten-state map's state of the card: its band, named as the map names it. Merged and Closed come first.
    pub(crate) fn stage(&self) -> Reviewed {
        let card = self.card;
        if card.pic.merged {
            return Reviewed::Merged;
        }
        if card.pic.closed {
            return Reviewed::Closed;
        }
        match self.word() {
            "reviewing" => Reviewed::ReviewingNow,
            "queued" => Reviewed::Queued,
            "ready" => Reviewed::Ready,
            "me" => Reviewed::YourTurn,
            "author" => Reviewed::AuthorsTurn,
            "skipped" => Reviewed::NotReviewed,
            _ if card.state == Pr::Draft => Reviewed::Draft,
            _ if card.pic.approvals > 0 => Reviewed::Approved,
            _ => Reviewed::Quiet,
        }
    }
}

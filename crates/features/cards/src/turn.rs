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

/// The lock of a review pass standing on the PR: a change request of yours whose body is the pass's own line.
pub fn lock(card: &Card) -> Option<&Lock> {
    card.pic
        .reviews
        .iter()
        .rfind(|review| review.mine && review.state == "CHANGES_REQUESTED" && review.lock.is_some())
        .and_then(|review| review.lock.as_ref())
}

/// What is new on a PR of someone else since your last pass, in the card's words; none when nothing is.
fn news(card: &Card) -> Option<String> {
    let pic = &card.pic;
    if pic.mine
        || pic.draft
        || card.level == "none"
        || lock(card).is_some()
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
    if card.pass_head.is_empty() && card.reviewed_at.is_empty() {
        return Some(format!("New PR by {}", card.author_name));
    }
    if !card.pass_head.is_empty() && card.pass_head != pic.head {
        return Some(format!("{} pushed new commits", card.author_name));
    }
    let replied: Vec<String> = pic.news().iter().map(|login| who(login)).collect();
    (!replied.is_empty()).then(|| format!("{} replied", replied.join(", ")))
}

/// Why a PR of someone else is settled (Quiet) though nothing is new: the author owes nothing, and you approved or a
/// Comments-only pass left nothing open. The words are the card's. None for your own PR or while the author owes something.
fn settled(card: &Card) -> Option<&'static str> {
    let pic = &card.pic;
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
    } else if card.level == "comments" && !pic.head.is_empty() && card.pass_head == pic.head {
        Some("Reviewed · comments only · nothing open")
    } else {
        None
    }
}

/// The turn the PR's state says: `skipped` (a rule leaves it out), `me`, `author` or `done`.
pub fn base(card: &Card) -> &'static str {
    match card.state {
        _ if card.level == "none" => "skipped",
        Pr::InReview => "me",
        Pr::Draft | Pr::Held => "done",
        _ if news(card).is_some() => "me",
        _ if settled(card).is_some() => "done",
        _ => "author",
    }
}

/// The turn the page draws the card under.
pub fn of(card: &Card) -> &'static str {
    let base = base(card);
    if base == "skipped" || card.state.is_set_aside() {
        base
    } else if card.review["background"]["phase"] == "reviewing" || lock(card).is_some() {
        "reviewing"
    } else if !card.review["queued"].is_null() {
        "queued"
    } else if base != "done"
        && card
            .offered
            .as_deref()
            .is_some_and(|head| head == card.pic.head)
    {
        "ready"
    } else {
        base
    }
}

/// The line of a pass that runs on the PR.
fn reviewing(card: &Card) -> String {
    lock(card).map_or_else(|| "Reviewing now".into(), Lock::line)
}

/// The card's one sentence for its `turn`.
pub fn reason(card: &Card, turn: &str) -> String {
    let who = if card.pic.author.is_empty() {
        "the author"
    } else {
        card.author_name.as_str()
    };
    match turn {
        "reviewing" => reviewing(card),
        "skipped" if card.review["background"]["phase"] == "reviewing" || lock(card).is_some() => {
            reviewing(card)
        }
        "skipped" => match card.level_why.as_str() {
            "" => "Not reviewed (global)".into(),
            why => format!("Not reviewed ({why})"),
        },
        "ready" => format!(
            "Reviewed at {}: nothing outstanding, ready for your approval",
            card.pic.head.get(..7).unwrap_or(&card.pic.head)
        ),
        "queued" if base(card) == "me" && card.review["queued"]["waitsForWorker"] == true => {
            news(card).unwrap_or_else(|| format!("Waits for a free worker · {who}"))
        }
        "queued" | "me" if base(card) == "me" => {
            news(card).unwrap_or_else(|| format!("Needs your review · {who}"))
        }
        "done" if card.state == Pr::Held => "Held by you".into(),
        "done" if card.state.is_set_aside() => card.word.clone(),
        "done" => settled(card).map_or_else(|| card.word.clone(), str::to_string),
        _ => card.say(),
    }
}

impl Card {
    /// The move by hand the card offers: `back` (a Held PR returns to Your turn) or `move` (a teammate's PR in Your
    /// turn, Ready or Author's turn goes to Quiet); none otherwise.
    pub fn quiet_by_hand(&self) -> Option<&'static str> {
        if self.state == Pr::Held {
            return Some("back");
        }
        matches!(of(self), "me" | "ready" | "author").then_some("move")
    }

    /// The ten-state map's state of the card: its band, named as the map names it. Merged and Closed come first.
    pub fn stage(&self) -> Reviewed {
        if self.pic.merged {
            return Reviewed::Merged;
        }
        if self.pic.closed {
            return Reviewed::Closed;
        }
        match of(self) {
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

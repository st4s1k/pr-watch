//! Whose turn a PR of someone else is, as the page's bands read it: `reviewing` (a pass runs or is paused), `queued`
//! (it waits for a worker), `ready` (a pass found nothing outstanding and left the approval to you), `me` (it waits for
//! your review), `author`, or `done` (a draft, held). The state says the last three; the review's note the rest.
//! What waits for you reads as the old app read it (`waiting_for_review` of dashboard/server.py): a PR no pass of yours
//! has ended on is "New PR by <name>", a push after the last pass "<name> pushed new commits", words after it
//! "<names> replied". The old app kept a mark per PR for that; here the mark is the pass's end (`pass-ended`, `pass-mark`).
use prw_pr::lockline::Lock;

use crate::read::Card;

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
        || card.not_reviewed
        || lock(card).is_some()
        || !matches!(card.state.as_str(), "waits_for_github" | "in_review")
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

/// The turn the PR's state says: `me`, `author` or `done`.
pub fn base(card: &Card) -> &'static str {
    match card.state.as_str() {
        "in_review" => "me",
        "draft" | "held" => "done",
        _ if news(card).is_some() => "me",
        _ => "author",
    }
}

/// The turn the page draws the card under.
pub fn of(card: &Card) -> &'static str {
    let base = base(card);
    if base == "done" {
        "done"
    } else if card.review["background"]["phase"] == "reviewing" || lock(card).is_some() {
        "reviewing"
    } else if !card.review["queued"].is_null() {
        "queued"
    } else if card
        .offered
        .as_deref()
        .is_some_and(|head| head == card.pic.head)
    {
        "ready"
    } else {
        base
    }
}

/// The card's one sentence for its `turn`.
pub fn reason(card: &Card, turn: &str) -> String {
    let who = if card.pic.author.is_empty() {
        "the author"
    } else {
        card.author_name.as_str()
    };
    match turn {
        "reviewing" => lock(card).map_or_else(|| "Reviewing now".into(), Lock::line),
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
        "done" => card.word.clone(),
        _ => card.say(),
    }
}

//! Whose turn a PR of someone else is, as the page's bands read it: `reviewing` (a pass runs or is paused), `queued`
//! (it waits for a worker), `ready` (a pass found nothing outstanding and left the approval to you), `me` (it waits for
//! your review), `author`, or `done` (a draft, held). The state says the last three; the review's note the rest.
use crate::read::Card;

/// The turn the PR's state says: `me`, `author` or `done`.
pub fn base(card: &Card) -> &'static str {
    match card.state.as_str() {
        "in_review" => "me",
        "draft" | "held" => "done",
        _ => "author",
    }
}

/// The turn the page draws the card under.
pub fn of(card: &Card) -> &'static str {
    let base = base(card);
    if base == "done" {
        "done"
    } else if card.review["background"]["phase"] == "reviewing" {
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
        card.pic.author.as_str()
    };
    match turn {
        "reviewing" => "Reviewing now".into(),
        "ready" => format!(
            "Reviewed at {}: nothing outstanding, ready for your approval",
            card.pic.head
        ),
        "queued" if base(card) == "me" && card.review["queued"]["waitsForWorker"] == true => {
            format!("Waits for a free worker · {who}")
        }
        "queued" | "me" if base(card) == "me" => format!("Needs your review · {who}"),
        "done" => card.word.clone(),
        _ => card.say(),
    }
}

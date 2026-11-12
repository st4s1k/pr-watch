//! A card's way to the merge, in its words: the one line the page's Merge step shows (`merge`: `{kind, text}`), and the
//! wait that holds it (`wait`: `{mark, after}`). Read from the kept state, picture and notes, never worked out again.
use prw_core::prkey::PrKey;
use serde_json::{json, Value};

use prw_pr::pr::Pr;
use prw_pr::waits::{Held, Mark};

use crate::read::Card;

fn plural(count: u32, one: &str) -> String {
    format!("{count} {one}{}", if count == 1 { "" } else { "s" })
}

/// Why GitHub blocks a merge the card holds for nothing: the checks it never ran that other PRs into its base ran,
/// else a rule of the repo PR Watch cannot read.
fn blocked(pic: &prw_pr::picture::Picture) -> String {
    if pic.missing_checks.is_empty() {
        "GitHub blocks the merge: a rule of the repo PR Watch cannot read".into()
    } else {
        format!(
            "GitHub blocks the merge: {} never ran on this PR",
            pic.missing_checks.join(", ")
        )
    }
}

/// What the PR waits for before it may merge, first thing first, or None when nothing holds it.
fn waits(card: &Card) -> Option<String> {
    let pic = &card.pic;
    let rows = [
        (pic.draft, "waits: it is a draft".to_string()),
        (
            card.review_waits(),
            "waits for its private review".to_string(),
        ),
        (
            card.unsettled() > 0,
            format!("waits for {}", plural(card.unsettled(), "open finding")),
        ),
        (
            card.state == Pr::Staged,
            "waits for your push of the fixes".to_string(),
        ),
        (
            pic.teammate_comments > 0,
            format!(
                "waits for {}",
                plural(pic.teammate_comments, "open comment")
            ),
        ),
        (
            pic.waits.iter().any(|wait| wait == "changes requested"),
            "waits: changes requested".to_string(),
        ),
        (pic.approvals == 0, "waits for an approval".to_string()),
        (pic.conflicts, "waits: it conflicts with main".to_string()),
        (pic.behind_main, "waits: behind main".to_string()),
        (pic.checks.failing > 0, "waits: a check failed".to_string()),
        (pic.checks.pending > 0, "waits for checks".to_string()),
        (pic.merge_state == "BLOCKED", blocked(pic)),
    ];
    rows.into_iter()
        .find(|(holds, _)| *holds)
        .map(|(_, text)| text)
}

/// `{kind, text}`, or null while Merge is off (the old card shows no line then): merged, base (the PR is into another branch than the repo's default one), refused (with GitHub's
/// why), held, waits, or ready. `auto` is the global Auto-merge switch.
pub fn line(card: &Card, auto: bool) -> Value {
    if !auto {
        return Value::Null;
    }
    if card.state == Pr::Merged {
        return json!({"kind": "merged", "text": "merged"});
    }
    if card.pic.main.is_empty() {
        return json!({"kind": "waits", "text": "waits for the next check"});
    }
    if !card.pic.into_main() {
        return json!({"kind": "base", "text": format!("not merged: its base is {}", card.pic.base)});
    }
    if card.state == Pr::MergeRefused {
        return json!({"kind": "refused", "text": format!("not merged: {}", card.refused)});
    }
    if let Some(held) = &card.held {
        return json!({"kind": "held", "text": held.text});
    }
    match waits(card) {
        Some(text) => json!({"kind": "waits", "text": text}),
        None if !card.auto_merge => {
            json!({"kind": "waits", "text": "waits: Auto-merge is off"})
        }
        None => json!({"kind": "ready", "text": "merges when approved and green"}),
    }
}

impl Card {
    /// A mark as the card reads it: `pr` is the PR it was set on (it holds that PR and the ones on it), null for a
    /// mark on the whole story; `ticket` is the story's key, or the card's ticket under a mark on a PR.
    fn mark(&self, held: &Held, mark: &Mark) -> Value {
        let on_pr = held.place.parse::<PrKey>().is_ok();
        json!({
            "who": mark.who, "what": mark.what, "link": mark.link, "by": mark.by, "at": mark.at,
            "ticket": if on_pr { &self.pic.ticket } else { &held.place },
            "pr": on_pr.then_some(&held.place),
        })
    }
}

/// `{mark, after}`: who the story waits for, or the PR it merges after.
pub fn wait(card: &Card) -> Value {
    match &card.held {
        Some(held) => json!({
            "mark": held.mark.as_ref().map(|kept| card.mark(held, kept)),
            "after": held.after.as_ref().map(|pr| json!({"pr": PrKey::shown_of(pr)})),
        }),
        None => json!({"mark": null, "after": null}),
    }
}

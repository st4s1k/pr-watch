//! A card's way to the merge, in its words: the one line the page's Merge step shows (`merge`: `{kind, text}`). Read
//! from the kept state, picture and notes, never worked out again.
use serde_json::{json, Value};

use prw_pr::pr::Pr;

use crate::card::Card;
use crate::ready::plural;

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

/// The line of one card's merge step.
pub(crate) struct MergeLine<'a> {
    card: &'a Card,
}

impl<'a> MergeLine<'a> {
    pub(crate) fn new(card: &'a Card) -> Self {
        Self { card }
    }

    /// What the PR waits for before it may merge, first thing first, or None when nothing holds it.
    fn waits(&self) -> Option<String> {
        let card = self.card;
        let pic = &card.pic;
        let rows = [
            (pic.draft, "waits: it is a draft".to_string()),
            (
                card.review.waits(),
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

    /// `{kind, text}`, or null while Merge is off (the old card shows no line then) unless the PR is yours to merge
    /// (`merge-you`, with its `url`): merged, base (the PR is into another branch than the repo's default one),
    /// refused (with GitHub's why), held, waits, ready, or merge-you. `auto` is the global Auto-merge switch.
    pub(crate) fn json(&self, auto: bool, url: &str) -> Value {
        let line = self.line(auto && self.card.merge.auto, url);
        if auto || line["kind"] == "merge-you" {
            line
        } else {
            Value::Null
        }
    }

    /// The line when it merges by itself (`merges`) or is yours to merge once nothing holds it.
    fn line(&self, merges: bool, url: &str) -> Value {
        let card = self.card;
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
            return json!({"kind": "refused", "text": format!("not merged: {}", card.merge.refused), "yours": card.merge.refused_yours});
        }
        if let Some(held) = &card.merge.held {
            return json!({"kind": "held", "text": held.text});
        }
        match self.waits() {
            Some(text) => json!({"kind": "waits", "text": text}),
            None if merges => json!({"kind": "ready", "text": "merges when approved and green"}),
            None => json!({"kind": "merge-you", "text": "Merge on GitHub ↗", "url": url}),
        }
    }
}

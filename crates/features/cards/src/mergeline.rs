use serde_json::{json, Value};

use prw_pr::pr::Pr;

use crate::card::Card;
use crate::ready::plural;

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

pub(crate) struct MergeLine<'a> {
    card: &'a Card,
}

impl<'a> MergeLine<'a> {
    pub(crate) fn new(card: &'a Card) -> Self {
        Self { card }
    }

    fn waits(&self) -> Option<String> {
        let card = self.card;
        let pic = &card.pic;
        let rows = [
            (pic.flags.draft, "waits: it is a draft".to_string()),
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
            (
                pic.main_diff.conflicts,
                "waits: it conflicts with main".to_string(),
            ),
            (pic.main_diff.behind_main, "waits: behind main".to_string()),
            (pic.checks.failing > 0, "waits: a check failed".to_string()),
            (pic.checks.pending > 0, "waits for checks".to_string()),
            (pic.merge_state == "BLOCKED", blocked(pic)),
        ];
        rows.into_iter()
            .find(|(holds, _)| *holds)
            .map(|(_, text)| text)
    }

    pub(crate) fn json(&self, auto: bool, url: &str) -> Value {
        let line = self.line(auto && self.card.merge.auto, url);
        if auto || line["kind"] == "merge-you" {
            line
        } else {
            Value::Null
        }
    }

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

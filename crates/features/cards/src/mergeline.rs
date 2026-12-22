use prw_pr::missing::Missing;
use prw_pr::pr::Pr;
use prw_types::clock;
use serde_json::{json, Value};

use crate::card::Card;
use crate::ready::plural;

pub(crate) struct MergeLine<'a> {
    card: &'a Card,
}

impl<'a> MergeLine<'a> {
    pub(crate) fn new(card: &'a Card) -> Self {
        Self { card }
    }

    pub(crate) fn words(missing: &Missing) -> String {
        match missing {
            Missing::Main => "waits for the next check".into(),
            Missing::Base(base) => format!("not merged: its base is {base}"),
            Missing::Held(text) => text.clone(),
            Missing::NotReadWhole(why) => {
                format!("waits: GitHub's answer was not whole: {why}")
            }
            Missing::Draft => "waits: it is a draft".into(),
            Missing::PrivateReview => "waits for its private review".into(),
            Missing::Push => "waits for your push of the fixes".into(),
            Missing::Findings(count) => format!("waits for {}", plural(*count, "open finding")),
            Missing::Comments(count) => format!("waits for {}", plural(*count, "open comment")),
            Missing::Reader(login) => format!("waits for {login} to read your reply"),
            Missing::ChangeAsked => "waits for a change you asked for".into(),
            Missing::ChangesRequested => "waits: changes requested".into(),
            Missing::Approval => "waits for an approval".into(),
            Missing::NewApproval => "waits for an approval of the new commit".into(),
            Missing::Conflicts => "waits: it conflicts with main".into(),
            Missing::Behind => "waits: behind main".into(),
            Missing::CheckFailed => "waits: a check failed".into(),
            Missing::Checks => "waits for checks".into(),
            Missing::FirstCheck(until) => {
                format!("waits for checks until {}", clock::local_time(*until))
            }
            Missing::Compare => "waits for a compare with main".into(),
            Missing::Mergeable => "waits for GitHub to check it merges".into(),
            Missing::Blocked(names) if names.is_empty() => {
                "GitHub blocks the merge: a rule of the repo PR Watch cannot read".into()
            }
            Missing::Blocked(names) => format!(
                "GitHub blocks the merge: {} never ran on this PR",
                names.join(", ")
            ),
        }
    }

    pub(crate) fn json(&self, auto: bool, url: &str) -> Value {
        let line = self.line(auto && self.card.merge.auto, url);
        if auto || matches!(line["kind"].as_str(), Some("merge-you" | "refused")) {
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
        let kind = match card.missing.first() {
            Some(Missing::Main) => "waits",
            Some(Missing::Base(_)) => "base",
            _ if card.state == Pr::MergeRefused => {
                return json!({"kind": "refused", "text": format!("not merged: {}", card.merge.refused), "yours": card.merge.refused_yours});
            }
            Some(Missing::Held(_)) => "held",
            Some(_) => "waits",
            None if merges => "ready",
            None => "merge-you",
        };
        match card.missing.first() {
            Some(missing) => json!({"kind": kind, "text": Self::words(missing)}),
            None if merges => json!({"kind": kind, "text": "merges when approved and green"}),
            None => json!({"kind": kind, "text": "Merge on GitHub ↗", "url": url}),
        }
    }
}

#[cfg(test)]
#[path = "tests/mergeline.rs"]
mod tests;

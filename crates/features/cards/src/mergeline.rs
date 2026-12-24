use prw_pr::missing::Missing;
use prw_pr::pr::Pr;
use prw_types::clock;
use serde_json::{json, Map, Value};

use crate::card::Card;
use crate::ready::plural;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MergeLineKind {
    #[default]
    Waits,
    Base,
    Refused,
    Held,
    Ready,
    MergeYou,
    Blocked,
    Merged,
}

impl MergeLineKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            MergeLineKind::Waits => "waits",
            MergeLineKind::Base => "base",
            MergeLineKind::Refused => "refused",
            MergeLineKind::Held => "held",
            MergeLineKind::Ready => "ready",
            MergeLineKind::MergeYou => "merge-you",
            MergeLineKind::Blocked => "blocked",
            MergeLineKind::Merged => "merged",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MergeLineState {
    pub kind: MergeLineKind,
    pub text: String,
    pub url: Option<String>,
    pub yours: Option<bool>,
}

impl MergeLineState {
    pub fn json(&self) -> Value {
        let mut map = Map::new();
        map.insert("kind".into(), json!(self.kind.as_str()));
        map.insert("text".into(), json!(self.text));
        if let Some(url) = &self.url {
            map.insert("url".into(), json!(url));
        }
        if let Some(yours) = self.yours {
            map.insert("yours".into(), json!(yours));
        }
        Value::Object(map)
    }
}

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
            Missing::TeammateReviewing(login) => format!("{login} is reviewing"),
            Missing::TeammateStopped(login) => {
                format!("{login}'s review stopped · blocks merge until finished or dismissed")
            }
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

    pub(crate) fn typed(&self, auto: bool, url: &str) -> Option<MergeLineState> {
        let line = self.line(auto && self.card.merge.auto, url);
        if auto || matches!(line.kind, MergeLineKind::MergeYou | MergeLineKind::Refused) {
            Some(line)
        } else {
            None
        }
    }

    #[cfg(test)]
    pub(crate) fn json(&self, auto: bool, url: &str) -> Value {
        self.typed(auto, url)
            .map_or(Value::Null, |line| line.json())
    }

    fn line(&self, merges: bool, url: &str) -> MergeLineState {
        let card = self.card;
        if card.state == Pr::Merged {
            return MergeLineState {
                kind: MergeLineKind::Merged,
                text: "merged".into(),
                ..MergeLineState::default()
            };
        }
        let kind = match card.missing.first() {
            Some(Missing::Main) => MergeLineKind::Waits,
            Some(Missing::Base(_)) => MergeLineKind::Base,
            _ if card.state == Pr::MergeRefused => {
                return MergeLineState {
                    kind: MergeLineKind::Refused,
                    text: format!("not merged: {}", card.merge.refused),
                    url: None,
                    yours: Some(card.merge.refused_yours),
                };
            }
            Some(Missing::Held(_)) => MergeLineKind::Held,
            Some(_) => MergeLineKind::Waits,
            None if merges => MergeLineKind::Ready,
            None => MergeLineKind::MergeYou,
        };
        match card.missing.first() {
            Some(missing) => MergeLineState {
                kind,
                text: Self::words(missing),
                ..MergeLineState::default()
            },
            None if merges => MergeLineState {
                kind,
                text: "merges when approved and green".into(),
                ..MergeLineState::default()
            },
            None => MergeLineState {
                kind,
                text: "Merge on GitHub ↗".into(),
                url: Some(url.to_string()),
                yours: None,
            },
        }
    }
}

#[cfg(test)]
#[path = "tests/mergeline.rs"]
mod tests;

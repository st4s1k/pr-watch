use prw_core::state::Event;
use prw_core::table::Who;
use prw_pr::debate::UNREAD;
use prw_pr::item::ItemEvent;
use prw_pr::items::{ITEM, SAID};
use prw_pr::rules::items::{ItemsRule, OwnerSnap};
use prw_store::decision::{Change, Decision, Move};
use prw_types::failure::{refused, usage, Failure};

const LIMIT: usize = 300;
const WAITING: [&str; 3] = ["open", "asked", "debating"];
const HEARD: &str = "heard";

const VERDICTS: [(&str, &[&str]); 5] = [
    ("agreed", &["the fix in a few words"]),
    ("not a problem", &["why it is not a problem"]),
    ("left as is", &["what stays open"]),
    (
        "round",
        &["the review's position", "your session's position"],
    ),
    (
        "repeated",
        &["the review's position", "your session's position"],
    ),
];
const SIDES: [&str; 2] = ["review", "session"];

pub struct VerdictSnap {
    pub key: String,
    pub id: String,
    pub row_found: bool,
    pub row_version: i64,
    pub row_state: String,
    pub row_word: String,
    pub row_said: String,
    pub state_word: String,
    pub kept_job: String,
    pub session: String,
    pub item_owners: Vec<String>,
    pub heard_before: [Vec<String>; 2],
}

pub struct VerdictOutcome {
    pub decision: Decision<()>,
    pub said: String,
    pub ended_wrong: bool,
}

pub struct SettleRule;

impl SettleRule {
    pub fn one_line(text: &str) -> String {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(LIMIT)
            .collect()
    }

    pub fn plain(text: &str) -> String {
        text.split(|c: char| !c.is_alphanumeric() && c != '_')
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn parse_verdict(word: &str, texts: &[&str]) -> Result<Vec<String>, Failure> {
        let (_, wants) = VERDICTS
            .iter()
            .find(|(name, _)| *name == word)
            .ok_or_else(|| {
                let names: Vec<&str> = VERDICTS.iter().map(|(name, _)| *name).collect();
                usage(format!("not a verdict: {word} ({})", names.join(", ")))
            })?;
        let cleaned: Vec<String> = texts.iter().map(|text| Self::one_line(text)).collect();
        if cleaned.len() != wants.len() || cleaned.iter().any(String::is_empty) {
            return Err(usage(format!("{word} takes {}", wants.join(" and "))));
        }
        Ok(cleaned)
    }

    pub fn check_waiting(snap: &VerdictSnap) -> Result<(), Failure> {
        if !snap.row_found {
            return Err(refused(format!("{} has no finding {}", snap.key, snap.id)));
        }
        if snap.row_state == "your_call" {
            return Err(refused(format!(
                "{} went to you ({}): you pick on the card",
                snap.id, snap.row_said
            )));
        }
        if !WAITING.contains(&snap.row_state.as_str()) {
            return Err(refused(format!(
                "{} is {}: it takes no verdict",
                snap.id, snap.row_word
            )));
        }
        Ok(())
    }

    fn decide_round(
        snap: &VerdictSnap,
        word: &str,
        item_key: &str,
        cleaned: &[String],
        changes: &mut Vec<Change>,
    ) -> (Option<ItemEvent>, Option<String>, String) {
        let mut again = word == "repeated";
        for ((side, text), before) in SIDES.iter().zip(cleaned).zip(&snap.heard_before) {
            let now = Self::plain(text);
            again |= before.contains(&now);
            let mut next = before.clone();
            next.push(now);
            changes.push(Change::NoteText {
                kind: HEARD,
                key: format!("{item_key}/{side}"),
                value: next.join("\n"),
            });
        }
        if again {
            let why = "a position repeated";
            (
                Some(ItemEvent::YourCall),
                Some(why.into()),
                format!("your call ({why}): it is yours now, answer it no more"),
            )
        } else {
            let event = (snap.row_state != "debating").then_some(ItemEvent::Debate);
            (event, None, "debating".into())
        }
    }

    pub fn decide_verdict(
        snap: &VerdictSnap,
        word: &str,
        texts: &[&str],
    ) -> Result<VerdictOutcome, Failure> {
        let cleaned = Self::parse_verdict(word, texts)?;
        Self::check_waiting(snap)?;
        let item_key = format!("{}/{}", snap.key, snap.id);
        let mut changes = vec![Change::Clear {
            kind: UNREAD,
            key: item_key.clone(),
        }];
        let (move_event, said_note, said, ended_wrong) = match word {
            "agreed" | "not a problem" | "left as is" => {
                let (event, ended_wrong) = match word {
                    "agreed" => (ItemEvent::Agree, false),
                    "not a problem" => (ItemEvent::NotRelevant, true),
                    _ => (ItemEvent::Leave, true),
                };
                (
                    Some(event),
                    Some(cleaned[0].clone()),
                    format!("{word}: {}", cleaned[0]),
                    ended_wrong,
                )
            }
            _ => {
                let (event, note, said) =
                    Self::decide_round(snap, word, &item_key, &cleaned, &mut changes);
                (event, note, said, false)
            }
        };
        if let Some(event) = move_event {
            ItemsRule::refuse_another_owner(&OwnerSnap {
                pr: &snap.key,
                item: &snap.id,
                state_word: &snap.state_word,
                kept_job: &snap.kept_job,
                yours: false,
                job: &snap.kept_job,
                item_owners: &snap.item_owners,
            })?;
            changes.push(Change::MoveSession(
                Move {
                    tbl: ITEM,
                    key: item_key.clone(),
                    event: event.word(),
                    by: Who::ANY_SESSION,
                    why: String::new(),
                    job_kind: None,
                    read: snap.row_version,
                },
                snap.session.clone(),
            ));
        }
        if let Some(value) = said_note {
            changes.push(Change::NoteText {
                kind: SAID,
                key: item_key,
                value,
            });
        }
        Ok(VerdictOutcome {
            decision: Decision {
                changes,
                actions: Vec::new(),
            },
            said,
            ended_wrong,
        })
    }
}

#[cfg(test)]
#[path = "tests/settle.rs"]
mod tests;

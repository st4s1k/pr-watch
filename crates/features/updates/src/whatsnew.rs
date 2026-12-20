use std::collections::HashMap;

use prw_answers::whatsnew::{Note, WhatsNew as WhatsNewAnswer, WhatsNewAsk};
use serde_json::Value;

use prw_core::git::Git;
use prw_core::here::Here;
use prw_types::version::Version;

use crate::notes::Notes;

const PAGE: usize = 5;
const SINCE_MOST: usize = 30;

pub struct WhatsNew {
    entries: Vec<Note>,
}

impl WhatsNew {
    fn since(&self, seen: &str, running: &str, app: bool) -> Vec<Note> {
        let entries = &self.entries;
        let Some(low) = Version::lead(seen).and_then(Version::parse) else {
            let own: Vec<Note> = entries
                .iter()
                .filter(|one| one.version.as_deref() == Some(running))
                .take(1)
                .cloned()
                .collect();
            return if app && !own.is_empty() {
                own
            } else {
                entries.iter().take(1).cloned().collect()
            };
        };
        let high = Version::parse(running);
        entries
            .iter()
            .filter(
                |entry| match entry.version.as_deref().and_then(Version::parse) {
                    None => !app && entry.title == "Unreleased",
                    Some(key) => low < key && high.is_none_or(|high| key <= high),
                },
            )
            .cloned()
            .collect()
    }

    fn before(&self, from: &str) -> Vec<Note> {
        let at = self
            .entries
            .iter()
            .position(|one| one.title == from)
            .map_or(self.entries.len(), |at| at + 1);
        self.entries[at..]
            .iter()
            .filter(|one| one.title != "Unreleased")
            .cloned()
            .collect()
    }

    pub fn refused_typed(message: impl Into<String>) -> WhatsNewAnswer {
        WhatsNewAnswer {
            ok: false,
            entries: Vec::new(),
            more: false,
            message: message.into(),
        }
    }

    pub fn refused(message: impl Into<String>) -> Value {
        serde_json::to_value(Self::refused_typed(message)).unwrap_or(Value::Null)
    }

    pub fn answer_typed(ask: &WhatsNewAsk, here: &Here, git: Option<&dyn Git>) -> WhatsNewAnswer {
        let all = WhatsNew {
            entries: Notes(&here.changelog()).notes(),
        };
        let running = here.version(git);
        let (found, most) = match ask {
            WhatsNewAsk::Since(wanted) => {
                (all.since(wanted, &running, here.app.is_some()), SINCE_MOST)
            }
            WhatsNewAsk::At(wanted) => (
                all.entries
                    .iter()
                    .filter(|one| one.version.as_deref() == Some(wanted.as_str()))
                    .cloned()
                    .collect(),
                1,
            ),
            WhatsNewAsk::Before(wanted) => (all.before(wanted), PAGE),
        };
        let shown: Vec<Note> = found.into_iter().take(most).collect();
        let more = shown
            .last()
            .is_some_and(|last| !all.before(&last.title).is_empty());
        WhatsNewAnswer {
            ok: true,
            entries: shown,
            more,
            message: String::new(),
        }
    }

    pub fn answer(query: &HashMap<String, String>, here: &Here, git: Option<&dyn Git>) -> Value {
        let ask = if let Some(wanted) = query.get("since") {
            WhatsNewAsk::Since(wanted.clone())
        } else if let Some(wanted) = query.get("at") {
            WhatsNewAsk::At(wanted.clone())
        } else if let Some(wanted) = query.get("before") {
            WhatsNewAsk::Before(wanted.clone())
        } else {
            return Self::refused("ask since, at or before");
        };
        serde_json::to_value(Self::answer_typed(&ask, here, git)).unwrap_or(Value::Null)
    }
}

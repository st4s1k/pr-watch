// What is open: one map of open or closed states, kept with the layout. The window owns it (DECISIONS "The window owns
// what is open; prw owns the data"). A fold never pressed shows its start, a rule the pane knows (or a start `prw` says);
// a press is kept here and wins over every start and every read after it.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Folds(BTreeMap<String, bool>);

impl Folds {
    /// Whether the fold of `key` is open: as pressed last, else as it `start`s
    pub fn open(&self, key: &str, start: bool) -> bool {
        self.0.get(key).copied().unwrap_or(start)
    }

    /// Keeps a press
    pub fn keep(&mut self, key: &str, open: bool) {
        self.0.insert(key.to_string(), open);
    }

    /// A part of a My PRs card (`ready`, `soft`, a row's name, `review`, `plan`, a replies part), by the card's key
    pub fn part(card: &str, part: &str) -> String {
        format!("mine {card} {part}")
    }

    /// A My PRs group (a story, a ticket with several PRs, "No ticket"), by its key
    pub fn group(key: &str) -> String {
        format!("group {key}")
    }

    /// A PR reviews band, by its name
    pub fn band(name: &str) -> String {
        format!("band {name}")
    }

    /// A Merged list's older lines ("2 more from yesterday"), by the list's name (`prs`, `mine`)
    pub fn merged(list: &str) -> String {
        format!("merged {list}")
    }

    /// A My tickets status fold, by its id
    pub fn status(id: &str) -> String {
        format!("status {id}")
    }

    /// The Advanced fold of a Settings section, by the section's key in the table (`reviews`)
    pub fn advanced(section: &str) -> String {
        format!("settings {section} advanced")
    }

    /// A My tickets story's rows, or a started ticket's card, by the ticket's key
    pub fn ticket(key: &str) -> String {
        format!("ticket {key}")
    }

    /// A draft a ticket's question names, folded under it, by the ticket's key and the draft's name
    pub fn draft(key: &str, name: &str) -> String {
        format!("draft {key}/{name}")
    }

    /// A question for others, opened in the band at the top of My tickets, by its ticket's key and its id
    pub fn question(key: &str, id: &str) -> String {
        format!("question {key}/{id}")
    }
}

// What is open: one map of open or closed states, kept with the layout. The window owns it (DECISIONS "The window owns
// what is open; prw owns the data"). A fold never pressed shows its start, a rule the pane knows (or a start `prw` says);
// a press is kept here and wins over every start and every read after it.
use crate::fold::Fold;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Folds(BTreeMap<String, bool>);

impl Folds {
    /// Whether the fold of `key` is open: as pressed last, else as it `start`s
    pub fn open(&self, key: &Fold, start: bool) -> bool {
        key.find(&self.0).unwrap_or(start)
    }

    /// Keeps a press
    pub fn keep(&mut self, key: &Fold, open: bool) {
        self.0.insert(key.joined(), open);
    }

    /// A part of a My PRs card (`ready`, `soft`, a row's name, `review`, `plan`, a replies part), by the card's key
    pub fn part<'a>(card: &'a str, part: &'a str) -> Fold<'a> {
        Fold::of(["mine ", card, " ", part])
    }

    /// A My PRs group (a story, a ticket with several PRs, "No ticket"), by its key
    pub fn group(key: &str) -> Fold<'_> {
        Fold::of(["group ", key, "", ""])
    }

    /// A PR reviews band, by its name
    pub fn band(name: &str) -> Fold<'_> {
        Fold::of(["band ", name, "", ""])
    }

    /// A Merged list's older lines ("2 more from yesterday"), by the list's name (`prs`, `mine`)
    pub fn merged(list: &str) -> Fold<'_> {
        Fold::of(["merged ", list, "", ""])
    }

    /// A My tickets status fold, by its id
    pub fn status(id: &str) -> Fold<'_> {
        Fold::of(["status ", id, "", ""])
    }

    /// The Advanced fold of a Settings section, by the section's key in the table (`reviews`)
    pub fn advanced(section: &str) -> Fold<'_> {
        Fold::of(["settings ", section, " advanced", ""])
    }

    /// A My tickets story's rows, or a started ticket's card, by the ticket's key
    pub fn ticket(key: &str) -> Fold<'_> {
        Fold::of(["ticket ", key, "", ""])
    }

    /// A draft a ticket's question names, folded under it, by the ticket's key and the draft's name
    pub fn draft<'a>(key: &'a str, name: &'a str) -> Fold<'a> {
        Fold::of(["draft ", key, "/", name])
    }

    /// A question for others, opened in the band at the top of My tickets, by its ticket's key and its id
    pub fn question<'a>(key: &'a str, id: &'a str) -> Fold<'a> {
        Fold::of(["question ", key, "/", id])
    }

    pub fn how(which: &str) -> Fold<'_> {
        Fold::of(["claude how ", which, "", ""])
    }

    pub fn repo(repo: &str) -> Fold<'_> {
        Fold::of(["repo details ", repo, "", ""])
    }

    pub fn again(press: &str) -> Fold<'_> {
        Fold::of(["again ", press, "", ""])
    }
}

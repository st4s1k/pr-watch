use crate::fold::Fold;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Folds(BTreeMap<String, bool>);

impl Folds {
    pub fn open(&self, key: &Fold, start: bool) -> bool {
        key.find(&self.0).unwrap_or(start)
    }

    pub fn keep(&mut self, key: &Fold, open: bool) {
        self.0.insert(key.joined(), open);
    }

    pub fn part<'a>(card: &'a str, part: &'a str) -> Fold<'a> {
        Fold::of(["mine ", card, " ", part])
    }

    pub fn review_part<'a>(key: &'a str, part: &'a str) -> Fold<'a> {
        Fold::of(["review ", key, " ", part])
    }

    pub fn ticket_part<'a>(key: &'a str, part: &'a str) -> Fold<'a> {
        Fold::of(["ticket ", key, " ", part])
    }

    pub fn group(key: &str) -> Fold<'_> {
        Fold::of(["group ", key, "", ""])
    }

    pub fn band(name: &str) -> Fold<'_> {
        Fold::of(["band ", name, "", ""])
    }

    pub fn merged(list: &str) -> Fold<'_> {
        Fold::of(["merged ", list, "", ""])
    }

    pub fn history(key: &str) -> Fold<'_> {
        Fold::of(["history ", key, "", ""])
    }

    pub fn history_sprint(id: &str) -> Fold<'_> {
        Fold::of(["history sprint:", id, "", ""])
    }

    pub fn history_story<'a>(sprint: &'a str, key: &'a str) -> Fold<'a> {
        Fold::of(["history story:", sprint, ":", key])
    }

    pub fn status(id: &str) -> Fold<'_> {
        Fold::of(["status ", id, "", ""])
    }

    pub fn advanced(section: &str) -> Fold<'_> {
        Fold::of(["settings ", section, " advanced", ""])
    }

    pub fn named<'a>(section: &'a str, name: &'a str) -> Fold<'a> {
        Fold::of(["settings ", section, " ", name])
    }

    pub fn ticket(key: &str) -> Fold<'_> {
        Fold::of(["ticket ", key, "", ""])
    }

    pub fn draft<'a>(key: &'a str, name: &'a str) -> Fold<'a> {
        Fold::of(["draft ", key, "/", name])
    }

    pub fn how(which: &str) -> Fold<'_> {
        Fold::of(["claude how ", which, "", ""])
    }

    pub fn never() -> Fold<'static> {
        Fold::of(["claude never", "", "", ""])
    }

    pub fn repo(repo: &str) -> Fold<'_> {
        Fold::of(["repo details ", repo, "", ""])
    }
}

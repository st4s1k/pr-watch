// A queue item the tests job makes: the bug items, the SonarQube items and the OSV items all take this one shape.
use regex::Regex;
use std::sync::LazyLock;

/// A queue item the job makes: its file's name (queue-add's <name>), its title and its whole text
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub name: String,
    pub title: String,
    pub text: String,
}

impl Item {
    /// An item's file name: `start`, then `words` with each run of other characters than letters and digits as one hyphen
    pub fn name_of(start: &str, words: &str) -> String {
        static OTHER: LazyLock<Regex> = LazyLock::new(|| Regex::new("[^A-Za-z0-9]+").expect("a fixed pattern"));
        format!("{start}-{}", OTHER.replace_all(words, "-"))
    }
}

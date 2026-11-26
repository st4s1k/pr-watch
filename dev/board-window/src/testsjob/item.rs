use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub name: String,
    pub title: String,
    pub text: String,
}

impl Item {
    pub fn name_of(start: &str, words: &str) -> String {
        static OTHER: LazyLock<Regex> =
            LazyLock::new(|| Regex::new("[^A-Za-z0-9]+").expect("a fixed pattern"));
        let name = format!("{start}-{}", OTHER.replace_all(words, "-"));
        name.chars()
            .take(40)
            .collect::<String>()
            .trim_end_matches('-')
            .to_string()
    }
}

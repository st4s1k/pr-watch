use crate::Error;
use regex::{Regex, RegexBuilder};
use std::sync::LazyLock;

pub struct Scrub;

impl Scrub {
    const EDGE: &'static str = "()[]{},;:. '\"/-";

    pub fn text(text: &str, pattern: Option<&str>) -> Result<(String, usize), Error> {
        static HOME: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r#"/Users/[^/\s`'"]+"#).expect("a fixed pattern"));
        let Some(pattern) = pattern else {
            return Ok((text.to_string(), 0));
        };
        let words = RegexBuilder::new(pattern)
            .case_insensitive(true)
            .multi_line(true)
            .build()
            .map_err(|e| Error::Failed(format!("the strings pattern does not compile: {e}")))?;
        let mut count = HOME.find_iter(text).count();
        let text = HOME.replace_all(text, "~");
        let text = words.replace_all(&text, |m: &regex::Captures| {
            count += 1;
            let word: Vec<char> = m[0].chars().collect();
            let lead = word
                .iter()
                .take_while(|c| Scrub::EDGE.contains(**c))
                .count();
            let tail = word
                .iter()
                .rev()
                .take_while(|c| Scrub::EDGE.contains(**c))
                .count();
            let middle = if word.iter().any(char::is_ascii_digit) {
                "…"
            } else {
                "team-repo"
            };
            format!(
                "{}{middle}{}",
                word[..lead].iter().collect::<String>(),
                word[word.len() - tail..].iter().collect::<String>()
            )
        });
        Ok((text.into_owned(), count))
    }

    pub fn said(count: usize) -> String {
        if count == 0 {
            return String::new();
        }
        format!(
            "scrubbed {count} personal or company string{} (the strings check)",
            if count == 1 { "" } else { "s" }
        )
    }
}

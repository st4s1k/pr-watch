// The strings of tests/strings.sh (the check the commit hook and the suite run) put out of a queue item as queue-add writes it
// (it replaced node's stringscrub.ts). 2026-10-06: queued items quoting a repo's name failed a suite; 2026-10-19: the bug runner's queue
// commit was refused for a home path and a team repo's name and it sat idle two days. Pure: the tool reads <repo>/tests/strings.sh
// and hands its text here.
use crate::Error;
use regex::{Regex, RegexBuilder};
use std::sync::LazyLock;

/// The strings of tests/strings.sh, put out of a text
pub struct Scrub;

impl Scrub {
    const EDGE: &'static str = "()[]{},;:. '\"/-"; // what a match may take in at its edges

    /// The pattern in the text of tests/strings.sh: read from it, so the two never differ; none without one
    pub fn pattern(strings_sh: &str) -> Option<String> {
        static GREP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"git grep \$mode -n -i -E "([^"]+)""#).expect("a fixed pattern"));
        strings_sh.lines().find_map(|line| GREP.captures(line).map(|c| c[1].to_string()))
    }

    /// (text, how many): a home path becomes ~, a match of the pattern "team-repo" (a match with a digit "…"), its edge characters kept.
    /// No pattern: the text as it is. A pattern that does not compile is why not
    pub fn text(text: &str, pattern: Option<&str>) -> Result<(String, usize), Error> {
        static HOME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"/Users/[^/\s`'"]+"#).expect("a fixed pattern"));
        let Some(pattern) = pattern else { return Ok((text.to_string(), 0)) };
        let words = RegexBuilder::new(pattern).case_insensitive(true).multi_line(true).build().map_err(|e| Error::Failed(format!("the strings pattern does not compile: {e}")))?;
        let mut count = HOME.find_iter(text).count();
        let text = HOME.replace_all(text, "~"); // a home path whatever the user, before the words are looked at
        let text = words.replace_all(&text, |m: &regex::Captures| {
            count += 1;
            let word: Vec<char> = m[0].chars().collect();
            let lead = word.iter().take_while(|c| Scrub::EDGE.contains(**c)).count();
            let tail = word.iter().rev().take_while(|c| Scrub::EDGE.contains(**c)).count();
            let middle = if word.iter().any(char::is_ascii_digit) { "…" } else { "team-repo" };
            format!("{}{middle}{}", word[..lead].iter().collect::<String>(), word[word.len() - tail..].iter().collect::<String>())
        });
        Ok((text.into_owned(), count))
    }

    /// The queue.log line for `count` strings put out ("" for none)
    pub fn said(count: usize) -> String {
        if count == 0 {
            return String::new();
        }
        format!("scrubbed {count} personal or company string{} (tests/run.sh's check)", if count == 1 { "" } else { "s" })
    }
}

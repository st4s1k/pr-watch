//! The words of prw as a list, and `prw <word> --help`: it answers whether the word exists. A word a session may run
//! says what it does in its kind's table (`prw guard words <kind>`); the others say where to read the list.
use prw_core::action::Word;
use prw_core::wire::{usage, Reply};

use crate::settingswords::SettingsWords;

/// The variable a launch sets to the kind of its session (`review`, `fix`, ...).
pub const KIND_VAR: &str = "PRW_SESSION_KIND";

const UNLISTED: [(Word, &str); 5] = [
    (
        Word::Press,
        "press a button of a card as your user; `prw press` alone lists the buttons",
    ),
    (
        Word::Sessions,
        "talk to the sessions of your chat's card: `<id> list`, `<id> read <who> [--last <n>]`, `<id> tell <who> \"<text>\"`",
    ),
    (
        Word::TicketDraft,
        "keep the draft of a ticket: `<id> set|body|edit|needs|like|show`",
    ),
    (Word::TicketReopen, "reopen the ticket in Jira: `<KEY>`"),
    (
        Word::TicketStart,
        "start the fix session of the ticket: `<KEY>`",
    ),
];

/// The words of a call, asked about.
pub struct Help<'a> {
    pub(crate) words: &'a [&'a str],
}

impl Help<'_> {
    /// Whether `word` is a word of prw that `help` lists, or a switch (`<id>-on`, `<id>-off`; `prw switches` lists them).
    pub fn known(word: &str) -> bool {
        Word::parse(word).is_some_and(Word::listed) || SettingsWords::is_switch(word)
    }

    /// The line that says a word is not one of prw's, with the list.
    pub fn unknown(&self) -> String {
        let listed: Vec<&str> = Word::ALL
            .iter()
            .filter(|word| word.listed())
            .map(|word| word.as_str())
            .collect();
        format!(
            "{} is not a word of prw: {}, and the switches `<id>-on` and `<id>-off`",
            self.words.join(" "),
            listed.join(", ")
        )
    }

    /// `prw <word> --help`: exit 0 for a word of prw, with what it does where a session's table says.
    pub fn answer(&self) -> Reply {
        self.answer_for(std::env::var(KIND_VAR).ok().as_deref())
    }

    /// Bare `prw help`: a session's own words, as `prw guard words <kind>` prints them; with no kind, the list of prw's.
    fn usage_for(kind: Option<&str>) -> String {
        match kind.and_then(prw_guard::parse_kind) {
            Some(kind) => prw_guard::KindWords(kind).block(),
            None => format!("{}\n", Help { words: &[] }.unknown().trim_start()),
        }
    }

    /// The same for a session of `kind` (the launch sets `PRW_SESSION_KIND`): the closing line names that kind.
    fn answer_for(&self, kind: Option<&str>) -> Reply {
        if matches!(self.words, [] | ["help"] | ["-h"]) {
            return Ok(Self::usage_for(kind));
        }
        let Some(first) = self.words.first().filter(|first| Self::known(first)) else {
            return Err(usage(self.unknown()));
        };
        let lists = match kind.filter(|kind| !kind.is_empty()) {
            Some(kind) if prw_guard::parse_kind(kind).is_none() => String::new(),
            kind => format!(
                "`prw guard words {}` lists the words of a session.\n",
                kind.unwrap_or("<kind>")
            ),
        };
        Ok(match Word::parse(first).and_then(Self::says) {
            Some(says) => format!("prw {first}: {says}\n{lists}"),
            None => format!("prw {first}: a word of prw.\n{lists}"),
        })
    }

    fn says(word: Word) -> Option<&'static str> {
        prw_guard::says(word).or_else(|| {
            UNLISTED
                .iter()
                .find(|(name, _)| *name == word)
                .map(|(_, says)| *says)
        })
    }
}

#[cfg(test)]
#[path = "tests/help.rs"]
mod tests;

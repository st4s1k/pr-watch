use prw_action::action::{Action, Word};
use prw_types::failure::{usage, Failure, Reply};

use crate::settingswords::SettingsWords;

pub const KIND_VAR: &str = "PRW_SESSION_KIND";

const UNLISTED: [(Word, &str); 5] = [
    (
        Word::Press,
        "press a button of a card or of a ticket's row as your user; `ticket-workflow press` alone lists the buttons",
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

pub struct Help<'a> {
    pub(crate) words: &'a [&'a str],
}

impl Help<'_> {
    pub fn known(word: &str) -> bool {
        Word::parse(word).is_some_and(Word::listed) || SettingsWords::is_switch(word)
    }

    pub fn unknown(&self) -> String {
        let listed: Vec<&str> = Word::ALL
            .iter()
            .filter(|word| word.listed())
            .map(|word| word.as_str())
            .collect();
        format!(
            "{} is not a word of ticket-workflow: {}, and the switches `<id>-on` and `<id>-off`",
            self.words.join(" "),
            listed.join(", ")
        )
    }

    pub fn refused(&self) -> Failure {
        match self.words.first().and_then(|first| Word::parse(first)) {
            Some(word) if word.listed() => Action::not_written("ticket-workflow", word),
            _ => usage(self.unknown()),
        }
    }

    pub fn answer(&self) -> Reply {
        self.answer_for(std::env::var(KIND_VAR).ok().as_deref())
    }

    fn usage_for(kind: Option<&str>) -> String {
        match kind.and_then(prw_guard::parse_kind) {
            Some(kind) => prw_guard::KindWords(kind).block(),
            None => format!("{}\n", Help { words: &[] }.unknown().trim_start()),
        }
    }

    fn answer_for(&self, kind: Option<&str>) -> Reply {
        if matches!(self.words, [] | ["help" | "-h"]) {
            return Ok(Self::usage_for(kind));
        }
        let Some(first) = self.words.first().filter(|first| Self::known(first)) else {
            return Err(usage(self.unknown()));
        };
        let lists = match kind.filter(|kind| !kind.is_empty()) {
            Some(kind) if prw_guard::parse_kind(kind).is_none() => String::new(),
            kind => format!(
                "`ticket-workflow guard words {}` lists the words of a session.\n",
                kind.unwrap_or("<kind>")
            ),
        };
        Ok(match Word::parse(first).and_then(Self::says) {
            Some(says) => format!("ticket-workflow {first}: {says}\n{lists}"),
            None => format!("ticket-workflow {first}: a word of ticket-workflow.\n{lists}"),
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

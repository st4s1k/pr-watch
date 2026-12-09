use prw_action::action::{Action, Word};
use prw_types::failure::{usage, Failure, Reply};

pub const KIND_VAR: &str = "PRW_SESSION_KIND";

pub const ALLOWED: [Word; 17] = [
    Word::Review,
    Word::ReviewNow,
    Word::ReviewMine,
    Word::ReviewStop,
    Word::QueueOrder,
    Word::AutoReviewHours,
    Word::Waiting,
    Word::MergeAfter,
    Word::Report,
    Word::Libfile,
    Word::Config,
    Word::Writing,
    Word::Jira,
    Word::Read,
    Word::Guard,
    Word::Event,
    Word::Version,
];

pub struct Help<'a> {
    pub(crate) words: &'a [&'a str],
}

impl Help<'_> {
    pub fn allows(word: Word) -> bool {
        ALLOWED.contains(&word)
    }

    pub fn known(word: &str) -> bool {
        Word::parse(word).is_some_and(Self::allows)
    }

    pub fn unknown(&self) -> String {
        let listed: Vec<&str> = ALLOWED.iter().map(|word| word.as_str()).collect();
        format!(
            "{} is not a word of pr-watch: {}",
            self.words.join(" "),
            listed.join(", ")
        )
    }

    pub fn refused(&self) -> Failure {
        match self.words.first().and_then(|first| Word::parse(first)) {
            Some(word) if Self::allows(word) => Action::not_written("pr-watch", word),
            Some(_) | None => usage(self.unknown()),
        }
    }

    pub fn answer(&self) -> Reply {
        self.answer_for(std::env::var(KIND_VAR).ok().as_deref())
    }

    fn usage_for(kind: Option<&str>) -> String {
        if let Some(kind) = kind.and_then(prw_guard::parse_kind) {
            prw_guard::KindWords(kind).block()
        } else {
            let listed: Vec<&str> = ALLOWED.iter().map(|word| word.as_str()).collect();
            format!("words of pr-watch: {}\n", listed.join(", "))
        }
    }

    pub fn answer_for(&self, kind: Option<&str>) -> Reply {
        if matches!(self.words, [] | ["help" | "-h"]) {
            return Ok(Self::usage_for(kind));
        }
        let Some(first) = self.words.first().filter(|first| Self::known(first)) else {
            return Err(usage(self.unknown()));
        };
        let lists = match kind.filter(|kind| !kind.is_empty()) {
            Some(kind) if prw_guard::parse_kind(kind).is_none() => String::new(),
            other => format!(
                "`pr-watch guard words {}` lists the words of a session.\n",
                other.unwrap_or("<kind>")
            ),
        };
        Ok(match Word::parse(first).and_then(Self::says) {
            Some(says) => format!("pr-watch {first}: {says}\n{lists}"),
            None => format!("pr-watch {first}: a word of pr-watch.\n{lists}"),
        })
    }

    fn says(word: Word) -> Option<&'static str> {
        prw_guard::says(word)
    }
}

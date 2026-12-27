use prw_action::action::{Action, Word};
use prw_core::session::Tool;
use prw_types::failure::{usage, Failure, Reply};

pub const KIND_VAR: &str = "PRW_SESSION_KIND";

const UNLISTED: [(Word, &str); 9] = [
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
    (
        Word::PrCreate,
        "open a pull request on GitHub: `<repo> --head <h> --base <b> --title <t> --body-file <f> [--draft]`",
    ),
    (
        Word::PrBase,
        "set a pull request's base branch on GitHub: `<repo#number> <branch>`",
    ),
    (
        Word::CommentEdit,
        "edit a GitHub PR or inline comment: `<repo> <id> --body-file <f> [--inline]`",
    ),
    (
        Word::CommentDelete,
        "delete a GitHub PR comment: `<repo> <id>`",
    ),
];

const PR_WATCH_WORDS: [Word; 17] = [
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

const PR_WATCH_LIST: WordList = WordList {
    tool: Tool::PrWatch,
    listed: |word| PR_WATCH_WORDS.contains(&word),
    switches: None,
};

const TICKET_WORKFLOW_LIST: WordList = WordList {
    tool: Tool::TicketWorkflow,
    listed: Word::listed,
    switches: Some(|word| word.ends_with("-on") || word.ends_with("-off")),
};

const WRAP_WIDTH: usize = 78;

pub struct WordList {
    pub tool: Tool,
    pub listed: fn(Word) -> bool,
    pub switches: Option<fn(&str) -> bool>,
}

impl WordList {
    pub fn for_tool(tool: Tool) -> &'static WordList {
        match tool {
            Tool::PrWatch => &PR_WATCH_LIST,
            Tool::TicketWorkflow => &TICKET_WORKFLOW_LIST,
        }
    }
}

pub struct Help<'a> {
    pub list: &'a WordList,
    pub words: &'a [&'a str],
}

impl Help<'_> {
    pub fn known(&self, word: &str) -> bool {
        Word::parse(word).is_some_and(self.list.listed)
            || self.list.switches.is_some_and(|is_switch| is_switch(word))
    }

    fn listed_words(&self) -> Vec<&'static str> {
        Word::ALL
            .iter()
            .filter(|word| (self.list.listed)(**word))
            .map(|word| word.as_str())
            .collect()
    }

    fn all(&self) -> String {
        let listed = self.listed_words();
        let switches = match self.list.switches {
            Some(_) => ", and the switches `<id>-on` and `<id>-off`",
            None => "",
        };
        format!("{}{switches}", listed.join(", "))
    }

    fn wrapped_words(&self) -> String {
        let mut lines = Vec::new();
        let mut current = String::from("  ");
        for word in self.listed_words() {
            let sep = if current.len() > 2 { ", " } else { "" };
            if current.len() > 2 && current.len() + sep.len() + word.len() > WRAP_WIDTH {
                current.push(',');
                lines.push(current);
                current = format!("  {word}");
            } else {
                current.push_str(sep);
                current.push_str(word);
            }
        }
        if current.len() > 2 {
            lines.push(current);
        }
        if self.list.switches.is_some() {
            lines.push("  and the switches `<id>-on` and `<id>-off`".into());
        }
        lines.join("\n")
    }

    pub fn unknown(&self) -> String {
        format!(
            "{} is not a word of {}: {}",
            self.words.join(" "),
            self.list.tool.binary(),
            self.all()
        )
    }

    pub fn refused(&self) -> Failure {
        match self.words.first().and_then(|first| Word::parse(first)) {
            Some(word) if (self.list.listed)(word) => {
                Action::not_written(self.list.tool.binary(), word)
            }
            Some(_) | None => usage(self.unknown()),
        }
    }

    pub fn answer(&self) -> Reply {
        self.answer_for(std::env::var(KIND_VAR).ok().as_deref())
    }

    fn usage_for(&self, kind: Option<&str>) -> String {
        match kind.and_then(prw_guard::parse_kind) {
            Some(kind) => prw_guard::KindWords(kind).block(),
            None => format!(
                "words of {}:\n{}\n",
                self.list.tool.binary(),
                self.wrapped_words()
            ),
        }
    }

    pub fn answer_for(&self, kind: Option<&str>) -> Reply {
        if matches!(self.words, [] | ["help" | "-h"]) {
            return Ok(self.usage_for(kind));
        }
        let Some(first) = self.words.first().filter(|first| self.known(first)) else {
            return Err(usage(self.unknown()));
        };
        let binary = self.list.tool.binary();
        let lists = match kind.filter(|kind| !kind.is_empty()) {
            Some(kind) if prw_guard::parse_kind(kind).is_none() => String::new(),
            other => format!(
                "`{binary} guard words {}` lists the words of a session.\n",
                other.unwrap_or("<kind>")
            ),
        };
        Ok(match Word::parse(first).and_then(says) {
            Some(says) => format!("{binary} {first}: {says}\n{lists}"),
            None => format!("{binary} {first}: a word of {binary}.\n{lists}"),
        })
    }
}

fn says(word: Word) -> Option<&'static str> {
    prw_guard::says(word).or_else(|| {
        UNLISTED
            .iter()
            .find(|(name, _)| *name == word)
            .map(|(_, says)| *says)
    })
}

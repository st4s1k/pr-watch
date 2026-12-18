use prw_action::action::{Ticket, Word};

use crate::Error;

pub(crate) struct KeptOff {
    step: &'static str,
    line: &'static str,
}

pub(crate) const STEPS: [KeptOff; 6] = [
    KeptOff {
        step: "cd",
        line: "cd stays off. Put the full path in the command, or run git on a folder of your session with \
               `git -C <folder>`",
    },
    KeptOff {
        step: "git fetch",
        line: "PR Watch fetched origin before your session started or went on, you do not. Read main with `git show \
               origin/main:<path>` or `git log origin/main`",
    },
    KeptOff {
        step: "helm",
        line: "helm stays off. Read the chart's own files (Chart.yaml, values.yaml, templates/) with the Read tool",
    },
    KeptOff {
        step: "curl",
        line: "curl stays off, because nobody watches what this session sends to other addresses. Read GitHub with PR Watch's \
               read words. For any other address, write in your notes what still needs checking",
    },
    KeptOff {
        step: "gh",
        line: "gh stays off. Read GitHub with PR Watch's read words",
    },
    KeptOff {
        step: "sqlite3",
        line: "sqlite3 stays off. Ask PR Watch through its tools instead of touching pr-watch.db",
    },
];

impl KeptOff {
    pub(crate) fn line(step: &str) -> Option<&'static str> {
        STEPS
            .iter()
            .find(|kept| kept.step == step)
            .map(|kept| kept.line)
    }

    pub(crate) fn chat_word(word: Word, key: Option<&str>) -> Option<Error> {
        matches!(word, Word::TicketReopen | Word::TicketStart)
            .then(|| Error::ChatOnly(Ticket::chat_only(word, key.unwrap_or("the ticket"))))
    }
}

use prw_action::action::{Ticket, Word};

use crate::Error;

pub(crate) struct KeptOff {
    step: &'static str,
    line: &'static str,
}

const STEPS: [KeptOff; 6] = [
    KeptOff {
        step: "git grep",
        line: "git grep stays off, because its -O option runs a command. Search with the Grep tool, or `grep` or `rg` on \
               the checkout; read main with `git show origin/main:<path>`",
    },
    KeptOff {
        step: "gh pr edit",
        line: "PR Watch edits a PR, you ask it: prw pr-edit <repo#number> [--title <text>] [--body-file <file>] [--base \
               <branch>]",
    },
    KeptOff {
        step: "git fetch",
        line: "PR Watch fetched origin before your session started or went on, you do not. Read main with `git show \
               origin/main:<path>` or `git log origin/main`",
    },
    KeptOff {
        step: "cp",
        line: "cp stays off. Save a copy with the Read and Write tools, in your session's scratchpad",
    },
    KeptOff {
        step: "sed -i",
        line: KeptOff::SED_IN_PLACE,
    },
    KeptOff {
        step: "helm",
        line: "helm stays off. Read the chart's own files (Chart.yaml, values.yaml, templates/) with the Read tool",
    },
];

impl KeptOff {
    pub(crate) const SED_IN_PLACE: &'static str =
        "sed -i stays off. Change a file with the Edit tool";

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

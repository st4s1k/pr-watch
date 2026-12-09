use prw_action::action::{Ticket, Word};

use crate::Error;

pub(crate) struct KeptOff {
    step: &'static str,
    line: &'static str,
}

const STEPS: [KeptOff; 14] = [
    KeptOff {
        step: "cd",
        line: "cd stays off. Put the full path in the command, or run git on a folder of your session with \
               `git -C <folder>`",
    },
    KeptOff {
        step: "git grep",
        line: "git grep stays off, because its -O option runs a command. Search with the Grep tool, or `grep` or `rg` on \
               the checkout; read main with `git show origin/main:<path>`",
    },
    KeptOff {
        step: "gh pr edit",
        line: "PR Watch edits a PR, you ask it: ticket-workflow pr-edit <repo#number> [--title <text>] [--body-file <file>] [--base \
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
    KeptOff {
        step: "file",
        line: "file stays off. Read the file with the Read tool",
    },
    KeptOff {
        step: "shellcheck",
        line: "shellcheck stays off. Check a script's syntax with `bash -n <script>`",
    },
    KeptOff {
        step: "git hash-object",
        line: "git hash-object stays off. Compare files with `git diff` or by reading both",
    },
    KeptOff {
        step: "gh repo clone",
        line: "gh repo clone stays off. Read another repo with `gh api repos/<owner>/<repo>/contents/<path>` or \
               `gh search code <text> --repo <owner>/<repo>`",
    },
    KeptOff {
        step: "curl",
        line: "curl stays off, because nobody watches what this session sends to other addresses. Read GitHub with \
               `gh api`. For any other address, write in your notes what still needs checking",
    },
    KeptOff {
        step: "mkdir",
        line: "mkdir stays off. The Write tool makes the parent folders of the file it writes",
    },
    KeptOff {
        step: "sqlite3",
        line: "sqlite3 stays off. Ask PR Watch through its tools instead of touching pr-watch.db",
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

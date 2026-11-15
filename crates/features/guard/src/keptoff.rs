//! The steps kept off on purpose: refused for every kind, and no gap in a kind's list. Each has the one line its
//! session hears, which says what to use instead.

/// One step kept off, by its first words, and the line its session hears.
pub(crate) struct KeptOff {
    step: &'static str,
    line: &'static str,
}

/// One row per step. `git grep`: its `-O` option runs a command. `gh pr edit`: PR Watch makes the edit, so the PR's
/// description has one writer. `git fetch`: PR Watch fetches, at a session's start and before a ticket's session goes
/// on, so a checkout has one writer of its refs. `cp`: a copy is saved with the Read and Write tools, so a file is
/// copied by no shell step.
const STEPS: [KeptOff; 4] = [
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
];

impl KeptOff {
    /// The line for `step` (a command's first words, as `git grep`) when it is kept off on purpose.
    pub(crate) fn line(step: &str) -> Option<&'static str> {
        STEPS
            .iter()
            .find(|kept| kept.step == step)
            .map(|kept| kept.line)
    }
}

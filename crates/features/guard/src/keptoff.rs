//! The steps kept off on purpose: refused for every kind, and no gap in a kind's list. Each has the one line its
//! session hears, which says what to use instead.

/// git commands, by name. `grep`: its `-O` option runs a command.
const GIT: [(&str, &str); 1] = [(
    "grep",
    "git grep stays off, because its -O option runs a command. Search with the Grep tool, or `grep` or `rg` on the \
     checkout; read main with `git show origin/main:<path>`",
)];

/// The line for a git command kept off on purpose.
pub(crate) fn git(sub: &str) -> Option<&'static str> {
    GIT.iter()
        .find(|(name, _)| *name == sub)
        .map(|(_, line)| *line)
}

/// True when `line` is the line of a step kept off on purpose.
pub(crate) fn says(line: &str) -> bool {
    GIT.iter().any(|(_, kept)| *kept == line)
}

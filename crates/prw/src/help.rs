//! The words of prw as a list, and `prw <word> --help`: it answers whether the word exists. A word a session may run
//! says what it does in its kind's table (`prw guard words <kind>`); the others say where to read the list.
use prw_core::wire::{usage, Reply};

use crate::settingswords;

/// Every first word of prw but the switches, which are `<id>-on` and `<id>-off` (`prw switches` lists them).
const WORDS: [&str; 87] = [
    "version",
    "db",
    "paths",
    "tables",
    "state",
    "check",
    "logs",
    "events",
    "report",
    "errors",
    "errors-ack",
    "health",
    "daily",
    "serve",
    "quit",
    "status",
    "run",
    "shutdown",
    "power-on",
    "reopen",
    "cards",
    "libfile",
    "host",
    "attach",
    "send",
    "screen",
    "sessions",
    "chat",
    "ticket-draft",
    "read",
    "event",
    "session-start",
    "guard",
    "mac-waits",
    "checkout",
    "fixes-staged",
    "reply",
    "switch",
    "conflicts-solved",
    "conflicts-call",
    "open",
    "ack",
    "not-mine",
    "comment",
    "change",
    "change-done",
    "claim",
    "unclaim",
    "now",
    "net-failed",
    "post-replies",
    "waiting",
    "threads",
    "resolve",
    "review-now",
    "review-mine",
    "review-stop",
    "queue-order",
    "review",
    "wait",
    "unwait",
    "check-staged",
    "check-call",
    "jira",
    "ticketboard",
    "tickets",
    "step",
    "pr-staged",
    "pr-edit",
    "ask",
    "unask",
    "question",
    "decided",
    "repo",
    "ticket-needed",
    "ticket-needed-done",
    "claim-ticket",
    "unclaim-ticket",
    "own",
    "notify-test",
    "auto-review-hours",
    "switches",
    "config",
    "rules",
    "install",
    "uninstall",
    "setup",
    "watch",
];

/// The words that are not in `WORDS` because they take the same shape: `update` and `writing` stand in the list below.
const MORE: [&str; 2] = ["update", "writing"];

/// Whether `word` is a word of prw.
pub fn known(word: &str) -> bool {
    WORDS.contains(&word) || MORE.contains(&word) || settingswords::is_switch(word)
}

/// The line that says a word is not one of prw's, with the list.
pub fn unknown(words: &[&str]) -> String {
    format!(
        "{} is not a word of prw: {}, {}, and the switches `<id>-on` and `<id>-off`",
        words.join(" "),
        WORDS.join(", "),
        MORE.join(", ")
    )
}

/// `prw <word> --help`: exit 0 for a word of prw, with what it does where a session's table says.
pub fn answer(words: &[&str]) -> Reply {
    let Some(first) = words.first().filter(|first| known(first)) else {
        return Err(usage(unknown(words)));
    };
    Ok(match prw_guard::says(first) {
        Some(says) => {
            format!("prw {first}: {says}\n`prw guard words <kind>` lists the words of a session.\n")
        }
        None => format!(
            "prw {first}: a word of prw. `prw guard words <kind>` lists the words of a session.\n"
        ),
    })
}

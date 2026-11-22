//! Screen 1, "Before you start": only what blocks, one row each with its fix. Claude Code and Docker are listed only
//! beside a blocker and never block. What is ready folds under one line.
use prw_core::statedir::StateDir;

use prw_install::check::{Check, Item, State};
use serde_json::{json, Value};

/// What a row says and offers, by the dependency's key: its title, the button of its fix and the line beside it.
const WORDS: [(&str, &str, &str, &str); 5] = [
    ("git", "git is not installed", "Install git", ""),
    (
        "gh",
        "GitHub CLI is not installed",
        "Install GitHub CLI",
        "",
    ),
    ("login", "GitHub: not signed in", "Sign in to GitHub", ""),
    (
        "claude",
        "Claude Code is not installed",
        "Install Claude Code",
        "Optional: without it PR Watch watches and notifies, and Claude does not review.",
    ),
    (
        "docker",
        "Docker is not installed",
        "Install Docker",
        "Optional: some reviews run extra checks in it.",
    ),
];
const NEEDED: [&str; 3] = ["git", "gh", "login"];

/// The title, the button and the note of a dependency's row, by its key; empty for a key with no row.
pub(crate) fn words(key: &str) -> (&'static str, &'static str, &'static str) {
    WORDS
        .iter()
        .find(|(known, ..)| *known == key)
        .map_or(("", "", ""), |(_, title, button, note)| {
            (*title, *button, *note)
        })
}

/// Screen 1's data.
pub struct Before;

impl Before {
    /// `after` is the line of a row that waits for another step, with no button; else empty.
    fn row(item: &Item, after: &str) -> Value {
        let (title, button, note) = words(item.key);
        let fix = item.fix.as_ref();
        json!({
            "key": item.key, "title": title, "button": button, "note": note,
            "optional": item.state == State::Optional,
            // a fix is a button that runs the system's installer when there is one, else the download page
            "installer": fix.is_some_and(|fix| fix.command.is_some()),
            "link": fix.map_or("", |fix| fix.link),
            "signin": item.key == "login",
            "after": after,
        })
    }

    /// The data of screen 1 for `host`: `blocked` is false on a ready computer, which never sees the screen.
    pub fn read(state_dir: &StateDir, host: &str) -> Value {
        let items = Check::new(state_dir).items_for(host);
        let blockers: Vec<&Item> = items
            .iter()
            .filter(|item| NEEDED.contains(&item.key) && item.state == State::Missing)
            .collect();
        // Without gh there is no login item: its row waits for the install, with no button.
        let waiting = Item {
            key: "login",
            state: State::Missing,
            text: String::new(),
            fix: None,
        };
        let waits = blockers.iter().any(|item| item.key == "gh")
            && !blockers.iter().any(|item| item.key == "login");
        let optional: Vec<&Item> = items
            .iter()
            .filter(|item| {
                item.state == State::Optional && ["claude", "docker"].contains(&item.key)
            })
            .collect();
        let ready: Vec<&Item> = items
            .iter()
            .filter(|item| {
                item.state == State::Ok
                    && ["git", "gh", "login", "docker", "claude"].contains(&item.key)
            })
            .collect();
        let names: Vec<&str> = ready
            .iter()
            .map(|item| match item.key {
                "gh" => "GitHub CLI",
                "login" => "GitHub sign-in",
                "docker" => "Docker",
                "claude" => "Claude Code",
                other => other,
            })
            .collect();
        let stop = if blockers.iter().any(|item| item.key == "login") {
            "Sign in to GitHub first."
        } else {
            "Install what is missing first."
        };
        json!({
            "blocked": !blockers.is_empty(), "stop": stop,
            "host": host,
            "rows": blockers.iter().map(|item| Self::row(item, ""))
                .chain(waits.then(|| Self::row(&waiting, "After the GitHub CLI is installed.")))
                .chain(optional.iter().map(|item| Self::row(item, "")))
                .collect::<Vec<_>>(),
            "ready_title": format!("Ready: {}", names.join(", ")),
            "ready": ready.iter().map(|item| item.text.clone()).collect::<Vec<_>>(),
            "claude": ready.iter().any(|item| item.key == "claude"),
        })
    }
}

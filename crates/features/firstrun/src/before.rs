use prw_install::check::{Check, Item, State};
use serde_json::{json, Value};

const WORDS: [(&str, &str, &str, &str); 6] = [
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
        "agy",
        "Antigravity is not installed",
        "Install Antigravity",
        "Optional: needed when Sessions run on is Antigravity.",
    ),
    (
        "docker",
        "Docker is not installed",
        "Install Docker",
        "Optional: some reviews run extra checks in it.",
    ),
];
const NEEDED: [&str; 3] = ["git", "gh", "login"];

pub(crate) fn words(key: &str) -> (&'static str, &'static str, &'static str) {
    WORDS
        .iter()
        .find(|(known, ..)| *known == key)
        .map_or(("", "", ""), |(_, title, button, note)| {
            (*title, *button, *note)
        })
}

pub struct Before;

impl Before {
    fn row(item: &Item, after: &str) -> Value {
        let (title, button, note) = words(item.key);
        let fix = item.fix.as_ref();
        json!({
            "key": item.key, "title": title, "button": button, "note": note,
            "optional": item.state == State::Optional,
            "installer": fix.is_some_and(|fix| fix.command.is_some()),
            "link": fix.map_or("", |fix| fix.link),
            "signin": item.key == "login",
            "after": after,
        })
    }

    pub fn read(check: &Check, host: &str) -> Value {
        let items = check.items_for(host);
        let blockers: Vec<&Item> = items
            .iter()
            .filter(|item| NEEDED.contains(&item.key) && item.state == State::Missing)
            .collect();
        let waiting = Item {
            key: "login",
            state: State::Missing,
            text: String::new(),
            fix: None,
            host: None,
        };
        let waits = blockers.iter().any(|item| item.key == "gh")
            && !blockers.iter().any(|item| item.key == "login");
        let optional: Vec<&Item> = items
            .iter()
            .filter(|item| {
                item.state == State::Optional && ["claude", "agy", "docker"].contains(&item.key)
            })
            .collect();
        let ready: Vec<&Item> = items
            .iter()
            .filter(|item| {
                item.state == State::Ok
                    && ["git", "gh", "login", "docker", "claude", "agy"].contains(&item.key)
            })
            .collect();
        let names: Vec<&str> = ready
            .iter()
            .map(|item| match item.key {
                "gh" => "GitHub CLI",
                "login" => "GitHub sign-in",
                "docker" => "Docker",
                "claude" => "Claude Code",
                "agy" => "Antigravity",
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

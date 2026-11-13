//! What changed on each PR since the last check (the page's "› each PR"), from the pictures before and now. A table of
//! (what to compare, the words), never an if-chain: a new kind of change is a new row.
use prw_core::prkey::PrKey;
use prw_pr::check::Report;
use prw_pr::picture::Picture;
use serde_json::{json, Value};

use crate::events::Event;
use crate::steps::line;

/// The words, and whether it needs a look (amber).
type Said = (String, bool);

fn head(old: &Picture, new: &Picture) -> Vec<Said> {
    if old.head.chars().take(7).ne(new.head.chars().take(7)) {
        vec![(
            format!("pushed {}", new.head.chars().take(7).collect::<String>()),
            false,
        )]
    } else {
        Vec::new()
    }
}

fn failing(picture: &Picture) -> Vec<&str> {
    picture
        .checks
        .rows
        .iter()
        .map(|row| row.name.as_str())
        .collect()
}

fn checks(old: &Picture, new: &Picture) -> Vec<Said> {
    let (before, now) = (failing(old), failing(new));
    before
        .iter()
        .filter(|name| !now.contains(name))
        .map(|name| (format!("{name} passed"), false))
        .chain(
            now.iter()
                .filter(|name| !before.contains(name))
                .map(|name| (format!("{name} failed"), true)),
        )
        .collect()
}

fn asks_changes(picture: &Picture) -> bool {
    picture.waits.iter().any(|wait| wait == "changes requested")
}

fn review(old: &Picture, new: &Picture) -> Vec<Said> {
    let mut found = Vec::new();
    if new.approvals > old.approvals {
        found.push(("approved".to_string(), false));
    }
    if asks_changes(new) && !asks_changes(old) {
        found.push(("changes requested".to_string(), false));
    }
    found
}

fn conflict(old: &Picture, new: &Picture) -> Vec<Said> {
    if new.conflicts && !old.conflicts {
        vec![("conflict with its base".to_string(), true)]
    } else {
        Vec::new()
    }
}

fn ended(old: &Picture, new: &Picture) -> Vec<Said> {
    if (new.merged || new.closed) && !(old.merged || old.closed) {
        vec![("closed or merged".to_string(), false)]
    } else {
        Vec::new()
    }
}

type Row = fn(&Picture, &Picture) -> Vec<Said>;
const ROWS: [Row; 5] = [head, checks, review, conflict, ended];

/// What moved on a PR read before and now.
pub fn moved(old: &Picture, new: &Picture) -> Vec<Said> {
    ROWS.iter().flat_map(|row| row(old, new)).collect()
}

fn pr(repo: &str, number: u64, said: Vec<Said>) -> Value {
    let said: Vec<Value> = said
        .iter()
        .map(|(text, amber)| line(text, *amber))
        .collect();
    json!({"repo": repo, "number": number, "said": if said.is_empty() { vec![line("no change", false)] } else { said }})
}

/// [{repo, number, said}] for every PR read, then every PR of a repo that failed ("not read: why"). `news`: the
/// watcher's look, "orders #167: comment from dana".
pub fn of(report: &Report, news: &[Event]) -> Value {
    let mut found: Vec<Value> = report
        .found
        .iter()
        .map(|picture| {
            let (repo, number) = PrKey::parts_of(&picture.key);
            let mut said = match report.before.get(&picture.key) {
                Some(old) => moved(old, picture),
                None if report.seen.contains(repo) => vec![("opened".to_string(), false)],
                None => vec![("first look".to_string(), false)],
            };
            said.extend(
                news.iter()
                    .filter(|event| event.key == picture.key)
                    .map(|event| {
                        (
                            event
                                .text
                                .split_once(": ")
                                .map_or(event.text.clone(), |(_, said)| said.to_string()),
                            false,
                        )
                    }),
            );
            pr(repo, number, said)
        })
        .collect();
    found.extend(
        report
            .unread
            .iter()
            .map(|(repo, number, why)| pr(repo, *number, vec![(format!("not read: {why}"), true)])),
    );
    Value::Array(found)
}

#[cfg(test)]
#[path = "tests/changes.rs"]
mod tests;

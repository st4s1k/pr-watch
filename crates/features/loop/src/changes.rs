//! What changed on each PR since the last check (the page's "› each PR"), from the pictures before and now. Each kind of
//! change is its own method of `Changes`; `moved` lists them: a new kind is a new line there.
use prw_core::prkey::PrKey;
use prw_pr::check::Report;
use prw_pr::picture::Picture;
use serde_json::{json, Value};

use crate::events::Event;
use crate::steps::line;

/// The words, and whether it needs a look (amber).
type Said = (String, bool);

/// What a PR looked like at the last check and now.
pub struct Changes<'a> {
    pub old: &'a Picture,
    pub new: &'a Picture,
}

fn failing(picture: &Picture) -> Vec<&str> {
    picture
        .checks
        .rows
        .iter()
        .map(|row| row.name.as_str())
        .collect()
}

fn asks_changes(picture: &Picture) -> bool {
    picture.waits.iter().any(|wait| wait == "changes requested")
}

impl Changes<'_> {
    fn head(&self) -> Vec<Said> {
        let (old, new) = (self.old, self.new);
        if old.head.chars().take(7).ne(new.head.chars().take(7)) {
            vec![(
                format!("pushed {}", new.head.chars().take(7).collect::<String>()),
                false,
            )]
        } else {
            Vec::new()
        }
    }

    fn checks(&self) -> Vec<Said> {
        let (old, new) = (self.old, self.new);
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

    fn review(&self) -> Vec<Said> {
        let (old, new) = (self.old, self.new);
        let mut found = Vec::new();
        if new.approvals > old.approvals {
            found.push(("approved".to_string(), false));
        }
        if asks_changes(new) && !asks_changes(old) {
            found.push(("changes requested".to_string(), false));
        }
        found
    }

    fn conflict(&self) -> Vec<Said> {
        let (old, new) = (self.old, self.new);
        if new.conflicts && !old.conflicts {
            vec![("conflict with its base".to_string(), true)]
        } else {
            Vec::new()
        }
    }

    fn ended(&self) -> Vec<Said> {
        let (old, new) = (self.old, self.new);
        if (new.merged || new.closed) && !(old.merged || old.closed) {
            vec![("closed or merged".to_string(), false)]
        } else {
            Vec::new()
        }
    }

    /// What moved on a PR read before and now.
    pub fn moved(&self) -> Vec<Said> {
        [
            self.head(),
            self.checks(),
            self.review(),
            self.conflict(),
            self.ended(),
        ]
        .concat()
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
        let mut found: Vec<Value> =
            report
                .found
                .iter()
                .map(|picture| {
                    let (repo, number) = PrKey::parts_of(&picture.key);
                    let mut said = match report.before.get(&picture.key) {
                        Some(old) => Changes { old, new: picture }.moved(),
                        None if report.seen.contains(repo) => vec![("opened".to_string(), false)],
                        None => vec![("first look".to_string(), false)],
                    };
                    said.extend(news.iter().filter(|event| event.key == picture.key).map(
                        |event| {
                            (
                                event
                                    .text
                                    .split_once(": ")
                                    .map_or(event.text.clone(), |(_, said)| said.to_string()),
                                false,
                            )
                        },
                    ));
                    Self::pr(repo, number, said)
                })
                .collect();
        found.extend(report.unread.iter().map(|(repo, number, why)| {
            Self::pr(repo, *number, vec![(format!("not read: {why}"), true)])
        }));
        Value::Array(found)
    }
}

#[cfg(test)]
#[path = "tests/changes.rs"]
mod tests;

use prw_pr::check::Report;
use prw_pr::picture::Picture;
use prw_types::prkey::PrKey;
use serde_json::{json, Value};

use crate::events::Event;
use crate::steps::line;

type Said = (String, bool);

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
        let (old_head, new_head) = (old.head_str(), new.head_str());
        if old_head.chars().take(7).ne(new_head.chars().take(7)) {
            vec![(
                format!("pushed {}", new_head.chars().take(7).collect::<String>()),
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
        if new.main_diff.conflicts && !old.main_diff.conflicts {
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

    fn pr(pr: &PrKey, said: &[Said]) -> Value {
        let said: Vec<Value> = said
            .iter()
            .map(|(text, amber)| line(text, *amber))
            .collect();
        json!({"repo": pr.repo(), "number": pr.number(), "said": if said.is_empty() { vec![line("no change", false)] } else { said }})
    }

    pub fn of(report: &Report, news: &[Event]) -> Value {
        let mut found: Vec<Value> = report
            .found
            .iter()
            .filter(|picture| {
                let (repo, number) = PrKey::parts_of(&picture.key);
                !report
                    .unread
                    .iter()
                    .any(|(cut, waits, _)| cut == repo && *waits == number)
            })
            .map(|picture| {
                let (repo, number) = PrKey::parts_of(&picture.key);
                let mut said = match report.before.get(&picture.key) {
                    Some(old) => Changes { old, new: picture }.moved(),
                    None if report.seen.contains(repo) => vec![("opened".to_string(), false)],
                    None => vec![("first look".to_string(), false)],
                };
                let named = failing(picture).iter().any(|name| {
                    said.iter()
                        .any(|(text, _)| *text == format!("{name} failed"))
                });
                for event in news.iter().filter(|event| event.key == picture.key) {
                    if event.kind == "red-check" && named {
                        continue;
                    }
                    let words = event
                        .text
                        .split_once(": ")
                        .map_or(event.text.as_str(), |(_, words)| words);
                    let ended = matches!(words, "merged" | "closed")
                        .then(|| said.iter().position(|(text, _)| text == "closed or merged"))
                        .flatten();
                    match ended {
                        Some(at) => said[at].0 = words.to_string(),
                        None if said.iter().all(|(text, _)| text != words) => {
                            said.push((words.to_string(), false));
                        }
                        None => {}
                    }
                }
                let pr = repo
                    .parse()
                    .map_or_else(|_| PrKey::empty(number), |name| PrKey::new(name, number));
                Self::pr(&pr, &said)
            })
            .collect();
        found.extend(report.unread.iter().map(|(repo, number, why)| {
            let pr = repo
                .parse()
                .map_or_else(|_| PrKey::empty(*number), |name| PrKey::new(name, *number));
            Self::pr(&pr, &[(format!("not read: {why}"), true)])
        }));
        Value::Array(found)
    }
}

#[cfg(test)]
#[path = "tests/changes.rs"]
mod tests;

//! What changed on each PR since the last check (the page's "› each PR"), from the pictures before and now. A table of
//! (what to compare, the words), never an if-chain: a new kind of change is a new row.
use prw_check::Report;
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
            let (repo, number) = picture.key.split_once('#').unwrap_or((&picture.key, ""));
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
            pr(repo, number.parse().unwrap_or(0), said)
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
mod tests {
    use super::*;
    use prw_pr::picture::{Checks, FailedCheck};

    fn red(names: &[&str]) -> Checks {
        Checks {
            failing: u32::try_from(names.len()).unwrap(),
            rows: names
                .iter()
                .map(|name| FailedCheck {
                    name: name.to_string(),
                    ..FailedCheck::default()
                })
                .collect(),
            ..Checks::default()
        }
    }

    fn said(old: &Picture, new: &Picture) -> Vec<String> {
        moved(old, new).into_iter().map(|(text, _)| text).collect()
    }

    #[test]
    fn a_push_a_check_a_review_a_conflict_and_an_end_each_have_their_words() {
        let old = Picture {
            head: "aaaaaaa1".into(),
            checks: red(&["lint"]),
            ..Picture::default()
        };
        let new = Picture {
            head: "bbbbbbb2".into(),
            checks: red(&["unit"]),
            approvals: 1,
            waits: vec!["changes requested".into()],
            conflicts: true,
            merged: true,
            ..Picture::default()
        };
        assert_eq!(
            said(&old, &new),
            [
                "pushed bbbbbbb",
                "lint passed",
                "unit failed",
                "approved",
                "changes requested",
                "conflict with its base",
                "closed or merged"
            ]
        );
        assert!(moved(&old, &new)[2].1, "a check that failed needs a look");
        assert_eq!(said(&new, &new), Vec::<String>::new());
    }

    #[test]
    fn a_pr_is_a_first_look_opened_not_read_or_no_change_and_the_news_follows() {
        let key = |number: u64| format!("orders#{number}");
        let pic = |number: u64| Picture {
            key: key(number),
            ..Picture::default()
        };
        let report = Report {
            repos: 1,
            calls: 0,
            secs: 0.0,
            names: 0,
            read: Vec::new(),
            unread: vec![("web".into(), 4, "took too long".into())],
            seen: ["orders".to_string()].into(),
            failed: Vec::new(),
            prs: Vec::new(),
            found: vec![pic(1), pic(2)],
            before: [(key(1), pic(1))].into(),
            jira: prw_tickets::Step {
                state: "done",
                summary: String::new(),
                lines: Vec::new(),
                seconds: 0.0,
            },
            main: Vec::new(),
        };
        let news = [Event {
            kind: "comment",
            key: key(1),
            text: "orders #1: comment from dana".into(),
        }];
        let told = of(&report, &news);
        let said = |at: usize| {
            told[at]["said"]
                .as_array()
                .unwrap()
                .iter()
                .map(|one| one["text"].as_str().unwrap())
                .collect::<Vec<_>>()
        };
        assert_eq!(said(0), ["comment from dana"]);
        assert_eq!(said(1), ["opened"]);
        assert_eq!(said(2), ["not read: took too long"]);
        assert_eq!(told[2]["said"][0]["amber"], true);
        let fresh = Report {
            seen: Default::default(),
            before: Default::default(),
            unread: Vec::new(),
            ..report
        };
        assert_eq!(of(&fresh, &[])[0]["said"][0]["text"], "first look");
    }
}

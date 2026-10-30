//! GET /api/activity: what PR Watch did under your name, newest first, a page at a time. Each kind is one row of
//! `KINDS`: the line of the actions log that says it, and how the sheet words it.
use std::path::Path;

use prw_core::{log, settings};
use serde_json::{json, Value};

use crate::lines;

const PER_PAGE: usize = 50;

/// What a line of the actions log says: the PR (`repo#number`) it starts with, if any, and the rest.
struct Said<'a> {
    repo: Option<&'a str>,
    number: Option<u64>,
    rest: &'a str,
}

fn said(text: &str) -> Said<'_> {
    let parsed = text.split_once(": ").and_then(|(key, rest)| {
        let (repo, number) = key.split_once('#')?;
        Some(Said {
            repo: Some(repo),
            number: Some(number.parse().ok()?),
            rest,
        })
    });
    parsed.unwrap_or(Said {
        repo: None,
        number: None,
        rest: text,
    })
}

struct Kind {
    id: &'static str,
    /// The short words, or None when the line is not this kind.
    short: fn(&Said) -> Option<String>,
}

const KINDS: [Kind; 3] = [
    Kind {
        id: "pass",
        short: |said| {
            let counts = said.rest.strip_prefix("check: ")?;
            let (read, _) = counts.split_once(" calls")?;
            let (read, _) = read.rsplit_once(", ")?;
            Some(format!("checked {read}"))
        },
    },
    Kind {
        id: "push",
        short: |said| (said.rest == "pushed").then(|| "pushed the fixes".to_string()),
    },
    Kind {
        id: "reply",
        short: |said| {
            said.rest
                .strip_prefix("replied in ")
                .map(|thread| format!("replied in {thread}"))
        },
    },
];

pub fn answer(state_dir: &Path, kind: &str, repo: &str, page: &str, now: i64) -> Value {
    let repos = settings::watched(state_dir);
    let keep = settings::keep_logs_days(state_dir);
    let mut items = Vec::new();
    for line in lines::all(state_dir, log::ACTIONS, keep, now) {
        let (at, text) = line.split_once(' ').unwrap_or((&line, ""));
        let said = said(text);
        let Some((kind, short)) = KINDS
            .iter()
            .find_map(|kind| Some((kind.id, (kind.short)(&said)?)))
        else {
            continue;
        };
        let url = said.repo.zip(said.number).and_then(|(name, number)| {
            let one = repos.iter().find(|one| one.name == name)?;
            Some(format!(
                "https://{}/{}/pull/{number}",
                one.host_or_default(),
                one.repo
            ))
        });
        items.push(json!({
            "at": at, "kind": kind, "repo": said.repo, "number": said.number,
            "text": short, "detail": text, "url": url,
        }));
    }
    items.reverse();
    let kinds: serde_json::Map<String, Value> = KINDS
        .iter()
        .map(|one| {
            (
                one.id.to_string(),
                json!(items.iter().filter(|item| item["kind"] == one.id).count()),
            )
        })
        .collect();
    let mut names: Vec<&str> = items
        .iter()
        .filter_map(|item| item["repo"].as_str())
        .collect();
    names.sort_unstable();
    names.dedup();
    let names = json!(names);
    let shown: Vec<&Value> = items
        .iter()
        .filter(|item| {
            (kind.is_empty() || item["kind"] == kind) && (repo.is_empty() || item["repo"] == repo)
        })
        .collect();
    let pages = shown.len().div_ceil(PER_PAGE).max(1);
    let at = page.parse::<usize>().unwrap_or(1).clamp(1, pages);
    json!({
        "items": shown.iter().skip((at - 1) * PER_PAGE).take(PER_PAGE).collect::<Vec<_>>(),
        "page": at, "pages": pages, "total": shown.len(), "kinds": kinds, "repos": names,
        "path": state_dir,
    })
}

//! GET /api/activity: what PR Watch did under your name, newest first, a page at a time. Each kind is one row of
//! `KINDS`: the line of the actions log that says it, and how the sheet words it.

use prw_core::config::Settings;
use prw_core::log;
use prw_core::statedir::StateDir;
use serde_json::{json, Value};

use crate::lines;

const PER_PAGE: usize = 50;

/// One line of the actions or settings log, worded for the sheet.
struct Said {
    kind: &'static str,
    repo: Option<String>,
    number: Option<u64>,
    short: String,
    /// The review or comment the line names, when GitHub gave one.
    link: Option<String>,
}

/// The sheet's filter kinds, in the order the page lists them.
const KINDS: [&str; 4] = ["guard", "review", "update", "config"];

/// Lines of the settings log that are Settings changes as they stand.
const SETTINGS_LINES: [&str; 3] = [
    "team preset",
    "settings imported from ",
    "watcher moved here from ",
];

fn config(short: String) -> Said {
    Said {
        kind: "config",
        repo: None,
        number: None,
        short,
        link: None,
    }
}

fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// `pr-watch [auto-]updated <from> -> <to>[ (app)]`.
fn update(text: &str) -> Option<Said> {
    let rest = text.strip_prefix("pr-watch ")?;
    let (how, rest) = match rest.strip_prefix("auto-updated ") {
        Some(rest) => ("Updated by itself", rest),
        None => ("Updated", rest.strip_prefix("updated ")?),
    };
    let mut words = rest.split(' ');
    let (from, arrow, to) = (words.next()?, words.next()?, words.next()?);
    let app = if words.next() == Some("(app)") {
        " (the app)"
    } else {
        ""
    };
    (arrow == "->").then(|| Said {
        kind: "update",
        repo: None,
        number: None,
        short: format!("{how} {from} → {to}{app}"),
        link: None,
    })
}

/// What the body of a `<name> PR <n>: <body>` line did: a background review, or a hold of the old Stale-main guard.
fn pr_action(body: &str) -> Option<(&'static str, String)> {
    let why = if body.contains("conflicts with") {
        "conflicts with main"
    } else {
        "checks ran on old main"
    };
    if let Some(review) = body.strip_prefix("background review ") {
        let what = review.split(" (tmux ").next()?.split("; ").next()?;
        if ["not started", "may be waiting", "dropped from"]
            .iter()
            .any(|start| what.starts_with(start))
        {
            return None;
        }
        let tail = if what == "started" {
            " in the background"
        } else {
            ""
        };
        return Some(("review", format!("review {what}{tail}")));
    }
    let released = body.find("released from ").and_then(|at| {
        let rest = &body[at + "released from ".len()..];
        let (from, reason) = rest.split_once(" (")?;
        let reason = reason.split_once(')')?.0;
        Some(format!("released: {reason} (from {from})"))
    });
    let short = if body.starts_with("request changes") {
        format!("held: {why}")
    } else if body.starts_with("comment: ") {
        format!("noted in a comment: {why}")
    } else if body.contains("unblocked from the dashboard") {
        "unblocked by you".to_string()
    } else if let Some(released) = released {
        released
    } else if body.starts_with("dismiss") && body.contains("cancelled its block") {
        "old hold dismissed: a new one replaces it".to_string()
    } else if body.starts_with("dismiss") {
        "released: checks now on latest main".to_string()
    } else {
        return None;
    };
    Some(("guard", short))
}

/// A line of the log (without its time) as the sheet words it; None for a line that is not such an action.
fn said(text: &str) -> Option<Said> {
    let (text, link) = match text.rsplit_once(" · ") {
        Some((front, url)) if url.starts_with("http") && !url.contains(' ') => {
            (front, Some(url.to_string()))
        }
        _ => (text, None),
    };
    if let Some(changed) = text.strip_prefix("config changed: ") {
        return Some(config(format!("Settings changed: {changed}")));
    }
    if SETTINGS_LINES.iter().any(|start| text.starts_with(start)) {
        return Some(config(capitalised(text)));
    }
    if let Some(done) = update(text) {
        return Some(done);
    }
    let (name, rest) = text.split_once(" PR ")?;
    let (number, body) = rest.split_once(": ")?;
    let number: u64 = number.parse().ok()?;
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return None;
    }
    let (kind, short) = pr_action(body)?;
    Some(Said {
        kind,
        repo: Some(name.to_string()),
        number: Some(number),
        short: format!("{name} #{number} {short}"),
        link,
    })
}

pub fn answer(state_dir: &StateDir, kind: &str, repo: &str, page: &str, now: i64) -> Value {
    let settings = Settings::of(state_dir);
    let (repos, keep) = (settings.watched(), settings.keep_logs_days());
    let mut lines: Vec<String> = [log::ACTIONS, log::SETTINGS]
        .iter()
        .flat_map(|name| lines::all(state_dir, name, keep, now))
        .collect();
    lines.sort();
    let mut items = Vec::new();
    for line in lines {
        let (at, text) = line.split_once(' ').unwrap_or((&line, ""));
        let Some(said) = said(text) else { continue };
        let url = said.link.clone().or_else(|| {
            let (name, number) = said.repo.as_deref().zip(said.number)?;
            Some(repos.iter().find(|one| one.name == name)?.pr_url(number))
        });
        items.push(json!({
            "at": at, "kind": said.kind, "repo": said.repo, "number": said.number,
            "text": said.short, "detail": text, "url": url,
        }));
    }
    items.reverse();
    let kinds: serde_json::Map<String, Value> = KINDS
        .iter()
        .map(|one| {
            (
                one.to_string(),
                json!(items.iter().filter(|item| item["kind"] == *one).count()),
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

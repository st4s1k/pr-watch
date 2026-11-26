use std::collections::HashMap;

use serde_json::{json, Value};

use crate::facts::Check;
use crate::jira::Card;
use crate::sessions::Me;
use crate::subtask::{Pr, Subtask};

const STALE: &str = "Stale main";

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub key: String,
    pub line: String,
    pub quiet: bool,
}

fn prs(subtasks: &[Subtask]) -> impl Iterator<Item = (&Subtask, &Pr)> {
    subtasks
        .iter()
        .flat_map(|s| s.prs.iter().map(move |p| (s, p)))
}

fn repo_of(url: &str) -> &str {
    url.rsplit('/').nth(2).unwrap_or("")
}

fn lead(s: &Subtask, p: &Pr) -> String {
    format!(
        "PR #{} in {} ({}: {})",
        p.number,
        repo_of(&p.url),
        s.key,
        p.title
    )
}

fn state_of(bucket: &str) -> Option<&'static str> {
    match bucket {
        "pass" => Some("green"),
        "skipping" => Some("skipped"),
        "fail" => Some("red"),
        _ => None,
    }
}

fn main_of(note: &str) -> String {
    let lower = note.to_ascii_lowercase();
    for (at, _) in note.char_indices() {
        for start in ["moved to", "latest main ("] {
            if !lower[at..].starts_with(start) {
                continue;
            }
            let rest = note[at + start.len()..].trim_start();
            let sha: String = rest
                .chars()
                .take_while(char::is_ascii_hexdigit)
                .take(7)
                .collect();
            if sha.len() == 7 {
                return sha;
            }
        }
    }
    String::new()
}

fn check_line(lead: &str, c: &Check, head: &str, state: &str, page: &str) -> String {
    let what = format!("{} on {head}: {state}", c.name);
    if state != "red" {
        return format!("{lead}: {what}");
    }
    if c.name == STALE {
        let note = if c.note.is_empty() {
            String::new()
        } else {
            format!(", \"{}\"", c.note)
        };
        return format!("{lead}: {what}{note} ({page})");
    }
    let url = if c.url.is_empty() {
        String::new()
    } else {
        format!(" ({})", c.url)
    };
    format!("{lead}: {what}{url}")
}

fn open_items(s: &Subtask, p: &Pr) -> Vec<Item> {
    let head: String = p.head.chars().take(7).collect();
    if head.is_empty() {
        return Vec::new();
    }
    let lead = lead(s, p);
    let required = p.checks.iter().filter(|c| c.required);
    required
        .filter_map(|c| {
            let state = state_of(&c.bucket)?;
            let main = if c.name == STALE {
                main_of(&c.note)
            } else {
                String::new()
            };
            let moved = if main.is_empty() {
                String::new()
            } else {
                format!("@{main}")
            };
            Some(Item {
                key: format!("{} {head} {}{moved} {state}", p.url, c.name),
                line: check_line(&lead, c, &head, state, &p.url),
                quiet: state != "red",
            })
        })
        .collect()
}

fn deploy_item(s: &Subtask, p: &Pr) -> Option<Item> {
    let deploy = p.deploy.as_ref().filter(|_| p.state == "MERGED")?;
    let ended = deploy.state == "deployed";
    if !ended && deploy.state != "deploy failed" {
        return None;
    }
    let run = if deploy.run.is_empty() {
        String::new()
    } else {
        format!(" ({})", deploy.run)
    };
    Some(Item {
        key: format!("{} {}", p.url, deploy.state),
        line: format!(
            "{} is merged into {base}, and its deploy run on {base} {}{run}",
            lead(s, p),
            if ended { "ended green" } else { "failed" },
            base = p.base
        ),
        quiet: ended,
    })
}

pub fn ci(subtasks: &[Subtask]) -> Option<Vec<Item>> {
    if !prs(subtasks).any(|(_, p)| !p.head.is_empty() || p.deploy.is_some()) {
        return None;
    }
    let items = prs(subtasks).flat_map(|(s, p)| match p.state.as_str() {
        "OPEN" => open_items(s, p),
        "MERGED" => deploy_item(s, p).into_iter().collect(),
        _ => Vec::new(),
    });
    Some(items.collect())
}

fn label(kind: &str) -> &'static str {
    match kind {
        "thread" => "review thread",
        "comment" => "conversation comment",
        "changes" => "review asking for changes",
        _ => "review",
    }
}

pub fn comments(subtasks: &[Subtask]) -> Vec<Item> {
    let mut items = Vec::new();
    for (s, p) in prs(subtasks).filter(|(_, p)| p.state == "OPEN") {
        for c in &p.said {
            let word = match c.kind.as_str() {
                "thread" => "thread",
                "comment" => "comment",
                _ => "review",
            };
            let place = if c.place.is_empty() {
                String::new()
            } else {
                format!(" on {}", c.place)
            };
            let text = if c.text.is_empty() {
                String::new()
            } else {
                format!(": \"{}\"", c.text)
            };
            items.push(Item {
                key: c.key.clone(),
                line: format!(
                    "{}: {} by {}{place}{text} ({word} {}, {})",
                    lead(s, p),
                    label(&c.kind),
                    c.by,
                    c.id,
                    c.url
                ),
                quiet: false,
            });
        }
    }
    items
}

fn waits_for(waits: &str, number: u64) -> bool {
    let tag = format!("#{number}");
    let after = |at: usize| waits[at + tag.len()..].chars().next();
    waits
        .match_indices(&tag)
        .any(|(at, _)| !after(at).is_some_and(|c| c.is_ascii_alphanumeric() || c == '_'))
}

pub fn merged(subtasks: &[Subtask]) -> (Vec<String>, Vec<Item>) {
    let mut open: Vec<String> = Vec::new();
    let mut said: Vec<Item> = Vec::new();
    for (s, p) in prs(subtasks) {
        if p.state == "OPEN" && !open.contains(&p.url) {
            open.push(p.url.clone());
        }
        if p.state != "MERGED" || said.iter().any(|i| i.key == p.url) {
            continue;
        }
        let mut waited: Vec<&str> = Vec::new();
        for x in subtasks.iter().filter(|x| waits_for(&x.waits, p.number)) {
            if !waited.contains(&x.key.as_str()) {
                waited.push(&x.key);
            }
        }
        let waiting = if waited.is_empty() {
            String::new()
        } else {
            format!(" {} waited for it.", waited.join(", "))
        };
        said.push(Item {
            key: p.url.clone(),
            line: format!("{} is merged into {}.{waiting}", lead(s, p), p.base),
            quiet: false,
        });
    }
    (open, said)
}

fn comment_id(url: &str) -> Option<&str> {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    url.split("focusedCommentId=").skip(1).find_map(|rest| {
        let end = rest.find(|c: char| !word(c)).unwrap_or(rest.len());
        (end > 0).then(|| &rest[..end])
    })
}

pub fn jira_comments(card: &Card) -> Vec<Item> {
    if !card.ok {
        return Vec::new();
    }
    let own: HashMap<&str, &str> = (card.tickets.iter().filter(|t| t.rel != "linked"))
        .map(|t| (t.key.as_str(), t.summary.as_str()))
        .collect();
    let comments = card
        .events
        .iter()
        .filter(|e| e.kind == "comment" && e.who != "you");
    comments
        .filter_map(|e| {
            let summary = own.get(e.key.as_str())?;
            let id = comment_id(&e.url).unwrap_or(&e.at);
            let named = if summary.is_empty() {
                String::new()
            } else {
                format!(" ({summary})")
            };
            let what = e.what.strip_prefix("comment: ").unwrap_or(&e.what);
            Some(Item {
                key: format!("jira:{}:{id}", e.key),
                line: format!(
                    "{}{named}: Jira comment by {}: \"{what}\" (comment {id}, {})",
                    e.key, e.who, e.url
                ),
                quiet: false,
            })
        })
        .collect()
}

pub fn items(list: &[Item]) -> Value {
    let one = |i: &Item| {
        let mut said = json!({"key": i.key, "line": i.line});
        if i.quiet {
            said["quiet"] = json!(true);
        }
        said
    };
    Value::Array(list.iter().map(one).collect())
}

pub fn json(subtasks: &[Subtask], me: &Option<Me>) -> Value {
    let own = me
        .as_ref()
        .is_some_and(|m| m.name.starts_with("plan-") || m.name.starts_with("build-"));
    let (open, told) = merged(subtasks);
    let (ci, comments) = match own {
        true => (Value::Null, Value::Null),
        false => (
            ci(subtasks).map_or(Value::Null, |i| items(&i)),
            items(&comments(subtasks)),
        ),
    };
    json!({"ci": ci, "comments": comments, "open": open, "merged": items(&told)})
}

#[cfg(test)]
#[path = "tests/news.rs"]
mod tests;

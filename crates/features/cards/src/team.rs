//! The teammates' open comments on a PR of yours: each thread, and the threads in groups per author.
use serde_json::{json, Value};

use prw_pr::picture::{Say, Thread};

use crate::card::Card;

/// The comment's first line for its row: the first line of words; a suggestion with none says so and shows its first
/// changed line, code shows its first line of code. "" for a comment with no text.
fn first_line(body: &str) -> String {
    let lines: Vec<&str> = body
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let fence = |line: &&str| line.starts_with("```") || line.starts_with("~~~");
    let Some(first) = lines.first() else {
        return String::new();
    };
    if !fence(first) {
        return first.to_string();
    }
    let code = lines.iter().skip(1).find(|line| !fence(line)).copied();
    match (first.contains("suggestion"), code) {
        (true, Some(code)) => format!("Suggested change: {code}"),
        (true, None) => "Suggested change".into(),
        (false, code) => code.unwrap_or_default().to_string(),
    }
}

/// One thread as the page reads it: its first comment's whole `text` and its first line, `words`, and its last three
/// comments (a thread kept before they were read lists the first alone).
fn comment(t: &Thread, resolved: bool) -> Value {
    let said = |one: &Say| json!({"by": one.by, "mine": one.mine, "text": one.text, "at": one.at, "url": one.url});
    let comments: Vec<Value> = if t.comments.is_empty() {
        vec![json!({"by": t.by, "mine": false, "text": t.body, "at": t.at, "url": t.url})]
    } else {
        t.comments.iter().map(said).collect()
    };
    json!({
        "id": t.id, "path": t.path, "line": t.line, "by": t.by, "name": t.name,
        "url": t.url, "kind": if t.kind.is_empty() { "thread" } else { &t.kind }, "resolved": resolved,
        "outdated": t.outdated, "answered": t.answered, "open": !resolved && t.open(), "mark": t.marked, "heard": t.mark(),
        "noted": t.closed && t.marked.is_empty(),
        "comments": comments,
        "words": first_line(&t.body),
    })
}

/// The teammates' open comments on a card.
pub(crate) struct Team<'a> {
    card: &'a Card,
}

impl<'a> Team<'a> {
    pub(crate) fn new(card: &'a Card) -> Self {
        Self { card }
    }

    /// The people whose last verdict asks for changes.
    fn changes_asked(&self) -> Vec<&str> {
        let mut last: Vec<(&str, &str)> = Vec::new();
        for review in
            self.card.pic.reviews.iter().filter(|r| {
                ["APPROVED", "CHANGES_REQUESTED", "DISMISSED"].contains(&r.state.as_str())
            })
        {
            last.retain(|(by, _)| *by != review.by);
            last.push((&review.by, &review.state));
        }
        last.into_iter()
            .filter(|(_, state)| *state == "CHANGES_REQUESTED")
            .map(|(by, _)| by)
            .collect()
    }

    /// The threads in groups per author, in the order the authors first appear: {by, name, count, ids}.
    fn groups(&self) -> Vec<Value> {
        let mut found: Vec<(&str, &str, Vec<&str>)> = Vec::new();
        for thread in &self.card.pic.threads {
            match found.iter_mut().find(|(by, ..)| *by == thread.by) {
                Some((.., ids)) => ids.push(&thread.id),
                None => found.push((&thread.by, &thread.name, vec![&thread.id])),
            }
        }
        found
            .into_iter()
            .map(|(by, name, ids)| json!({"by": by, "name": name, "count": ids.len(), "ids": ids}))
            .collect()
    }

    /// {count, items, changesRequested, threads, groups}: `items` are the card's open comment rows.
    pub(crate) fn json(&self) -> Value {
        let threads: Vec<Value> = self
            .card
            .pic
            .threads
            .iter()
            .map(|t| {
                let mut found = comment(t, false);
                found["label"] = json!(self.card.pic.label(&t.id));
                found["said"] = self.card.said[&t.id].clone();
                found
            })
            // a thread GitHub has resolved stays, muted: nothing waits on it and it is not counted
            .chain(
                self.card
                    .pic
                    .resolved_threads
                    .iter()
                    .map(|t| comment(t, true)),
            )
            .collect();
        json!({
            "count": self.card.pic.teammate_comments, "items": self.card.items.comments(), "changesRequested": self.changes_asked(),
            "threads": threads, "groups": self.groups(),
        })
    }
}

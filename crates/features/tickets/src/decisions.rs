//! A story's decisions as a private review reads them (bin/tickets/decisions.py and architectask.py are the reference).
//! The review reads each decision that no later one settles, and gives each a verdict in its findings file's
//! `decisions`: "agree", "doc lag" or "against". An "against" is asked of the architect once per decision, on the
//! PR's ticket; the architect's answer is a new decision that settles the old one (`others::answer`).
use std::collections::HashSet;

use prw_core::prkey::PrKey;
use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::{others, words};

/// The role a decision's question goes to.
const ARCHITECT: &str = "architect";
/// What the question blocks: the card's "Waits for a decision" point reads it.
const BLOCKS: &str = "The merge: the review says not ready.";
/// Words of each side in the question's title: one sentence of 25 at most.
const SHORT: usize = 8;
const HEAD: &str = "the story's decisions: read each as you read the ticket, then give each its verdict in the findings file's \"decisions\": agree, doc lag or against (pr-review's \"Decisions\")";

fn linked(link: &str) -> bool {
    (link.starts_with("http://") || link.starts_with("https://"))
        && !link.contains(char::is_whitespace)
}

/// `found` without the decisions a later one settles.
pub(crate) fn standing_of(found: Vec<Value>) -> Vec<Value> {
    let settled: HashSet<String> = found
        .iter()
        .filter_map(|one| one["settles"].as_str().map(String::from))
        .collect();
    found
        .into_iter()
        .filter(|one| !one["id"].as_str().is_some_and(|id| settled.contains(id)))
        .collect()
}

/// The decisions of `ticket`'s story a private review reads, oldest first.
pub fn standing(conn: &Connection, ticket: &str) -> Vec<Value> {
    standing_of(others::decisions(conn, &others::story_of(conn, ticket)))
}

/// The first line of a text, cut at its first sentence and at `words` words, its end stop gone.
fn first(text: &str, words: usize) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("");
    let end = line
        .char_indices()
        .zip(line.chars().skip(1))
        .find(|((_, one), next)| ".!?".contains(*one) && next.is_whitespace())
        .map_or(line.len(), |((at, one), _)| at + one.len_utf8());
    let cut: Vec<&str> = line[..end].split_whitespace().take(words).collect();
    cut.join(" ").trim_end_matches(['.', '!', '?']).to_string()
}

/// The private review's start lines for the story's decisions: the head, then each decision with its whole text; none
/// without a decision.
pub fn lines(conn: &Connection, ticket: &str) -> Vec<String> {
    let found = standing(conn, ticket);
    let mut said = Vec::new();
    for one in &found {
        let text = one["text"].as_str().unwrap_or("");
        let at = one["at"].as_str().unwrap_or("");
        said.push(format!(
            "decision {} of {} ({}): {}.",
            one["id"].as_str().unwrap_or(""),
            &at[..at.len().min(10)],
            one["link"].as_str().unwrap_or(""),
            first(text, 20),
        ));
        said.extend(text.lines().map(|line| format!("  {line}")));
    }
    if !said.is_empty() {
        said.insert(0, HEAD.into());
    }
    said
}

/// The architect's question about one decision: what the architecture says now against what the thread agreed.
fn parts(verdict: &Value, decision: &Value, pr: &PrKey) -> Value {
    let says = first(verdict["says"].as_str().unwrap_or(""), 20);
    let agreed = first(decision["text"].as_str().unwrap_or(""), 20);
    let link = verdict["link"]
        .as_str()
        .map(str::trim)
        .filter(|link| linked(link));
    let link = link.unwrap_or_else(|| decision["link"].as_str().unwrap_or(""));
    let at = decision["at"].as_str().unwrap_or("");
    json!({
        "title": format!("Architecture now says {}, the thread agreed {}: which holds?",
            first(&says, SHORT), first(&agreed, SHORT)),
        "why": "The architecture changed after the decision, and the two disagree.",
        "case": format!("PR #{} in {} follows the decision of {}.", pr.number(), pr.repo(), &at[..at.len().min(10)]),
        "rules": [
            {"name": "The architecture now", "link": link, "says": format!("{says}.")},
            {"name": format!("Decision {}", decision["id"].as_str().unwrap_or("")),
                "link": decision["link"], "says": format!("{agreed}.")},
        ],
        "today": "The code follows the decision.",
        "choices": ["The decision holds: the architecture is updated.", "The architecture holds: the PR changes."],
        "pick": "a", "pickWhy": "the PR follows it today.",
        "checked": "The story's decisions and the architecture at its newest commit.",
    })
}

/// Each "against" verdict of the review of PR `pr` (`<repo>#<number>`) of ticket `ticket`, asked of the architect on
/// the ticket, once per decision: the ids of the questions asked now.
pub fn ask_architect(
    conn: &mut Connection,
    ticket: &str,
    pr: &str,
    (verdicts, now): (&[Value], i64),
) -> Result<Vec<String>, String> {
    let named = pr.parse::<PrKey>().map_err(|bad| bad.to_string())?;
    let kept = standing(conn, ticket);
    let (keys, _) = others::card(conn, &others::story_of(conn, ticket));
    let mut asked: HashSet<String> = keys
        .iter()
        .flat_map(|key| words::questions(conn, key))
        .filter_map(|one| one["decision"].as_str().map(String::from))
        .collect();
    let mut found = Vec::new();
    for verdict in verdicts.iter().filter(|one| one["verdict"] == "against") {
        let Some(decision) = kept.iter().find(|one| one["id"] == verdict["id"]) else {
            continue;
        };
        let id = decision["id"].as_str().unwrap_or("");
        if !asked.insert(id.to_string()) {
            continue;
        }
        let said = parts(verdict, decision, &named);
        found.push(words::add_question(
            conn,
            ticket,
            (ARCHITECT, BLOCKS, &said),
            (Some(pr), Some(id)),
            now,
        )?);
    }
    Ok(found)
}

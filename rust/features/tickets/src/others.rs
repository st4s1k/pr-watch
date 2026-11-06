//! Questions for others and decisions. A session leaves a question for someone else with `prw question`; the tab lists
//! it, and your answer (a text and the link to where it was decided) goes to the session, is kept with the question and
//! becomes a decision of the story, as an agreement you add yourself with its link does. The newest decision wins.
use std::path::Path;

use prw_core::store::Connection;
use prw_core::{clock, keep};
use serde_json::{json, Value};

use crate::{read, words, work};

const DECISIONS: &str = "ticket-decisions";
/// The longest answer or agreement, in characters: a pasted thread fits.
pub(crate) const LONGEST: usize = 20000;
const NO_LINK: &str = "Add the link to where it was decided: a decision is cited by its link";

/// The story a ticket's decisions belong to: its parent's key, else its own.
pub fn story_of(conn: &Connection, key: &str) -> String {
    let data = read::kept(conn);
    read::all(&data)
        .into_iter()
        .find(|row| row["key"] == key)
        .and_then(|row| row["parent"]["key"].as_str().map(String::from))
        .unwrap_or_else(|| key.to_string())
}

/// The card of a story: its own key and its subtasks', and the PRs of those tickets as `<repo>#<number>`.
pub fn card(conn: &Connection, story: &str) -> (Vec<String>, Vec<String>) {
    let data = read::kept(conn);
    let mut keys = vec![story.to_string()];
    keys.extend(
        read::all(&data)
            .iter()
            .filter(|row| row["parent"]["key"] == story)
            .filter_map(|row| row["key"].as_str().map(String::from)),
    );
    let by_ticket = crate::prs::by_ticket(conn);
    let prs = keys
        .iter()
        .flat_map(|key| {
            by_ticket
                .get(key)
                .into_iter()
                .flatten()
                .map(crate::prs::Pr::key)
        })
        .collect();
    (keys, prs)
}

/// The decisions of `story`, oldest first.
pub fn decisions(conn: &Connection, story: &str) -> Vec<Value> {
    keep::note_get(conn, DECISIONS, story)
        .ok()
        .flatten()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// {story: its standing decisions, newest first} for the stories that have any.
fn all_decisions(conn: &Connection, keys: &[&str]) -> Value {
    let mut shown = serde_json::Map::new();
    for key in keys {
        let mut found = crate::decisions::standing_of(decisions(conn, key));
        if !found.is_empty() {
            found.reverse();
            shown.insert(key.to_string(), Value::Array(found));
        }
    }
    Value::Object(shown)
}

/// One question as the list draws it: its ticket, its kind ("blocks" while it stops the ticket, else "built"), the title,
/// who decides, when it was asked, what it blocks ("" for nothing) and the two copy texts. `site` is Jira's address.
fn listed(mut one: Value, key: &str, site: &str) -> Value {
    one["key"] = json!(key);
    let blocks = words::blocks_of(&one).to_string();
    one["kind"] = json!(if blocks.is_empty() { "built" } else { "blocks" });
    one["blocks"] = json!(blocks);
    one["title"] = one["parts"]["title"].clone();
    one["role"] = one["for"].clone();
    one["at"] = one["asked"].clone();
    one["copies"] = crate::questioncopy::copies(&one, site);
    one
}

/// The questions for others of the tickets in `keys`, newest first, each with its ticket. One whose answer its session
/// has read leaves the list (it stays kept, whole).
fn questions(conn: &Connection, keys: &[&str], site: &str) -> Vec<Value> {
    let mut found: Vec<Value> = keys
        .iter()
        .flat_map(|key| {
            words::questions(conn, key)
                .into_iter()
                .filter(|one| one["decided"].is_null())
                .map(move |one| listed(one, key, site))
        })
        .collect();
    found.sort_by(|a, b| b["asked"].as_str().cmp(&a["asked"].as_str()));
    found
}

/// The tab's `questions` and `decisions`, for the tickets the read holds. `site` is Jira's address.
pub fn tab(conn: &Connection, keys: &[&str], site: &str) -> (Vec<Value>, Value) {
    (questions(conn, keys, site), all_decisions(conn, keys))
}

fn checked(text: &str, link: &str) -> Result<(String, String), String> {
    let (text, link) = (text.trim(), link.trim());
    if text.is_empty() || text.chars().count() > LONGEST {
        return Err(format!("An answer is 1 to {LONGEST} characters"));
    }
    let linked = (link.starts_with("http://") || link.starts_with("https://"))
        && !link.contains(char::is_whitespace);
    if !linked {
        return Err(NO_LINK.into());
    }
    Ok((text.into(), link.into()))
}

/// Keep a decision on `key`'s story. `question`: the `<KEY>/<id>` it answers; `settles`: the decision it replaces.
fn add(
    conn: &mut Connection,
    key: &str,
    (text, link): (&str, &str),
    (question, settles): (Option<&str>, Option<&str>),
    now: i64,
) -> Result<(), String> {
    let story = story_of(conn, key);
    let mut all = decisions(conn, &story);
    let id = format!("d{}", all.len() + 1);
    let mut one = json!({"id": id, "text": text, "link": link, "at": clock::stamp(now), "question": question});
    if let Some(old) = settles {
        one["settles"] = json!(old);
    }
    all.push(one);
    keep::note_put(conn, DECISIONS, &story, &Value::Array(all).to_string())
        .map_err(|failure| failure.line)
}

/// Add a decision: an agreement you reached, with its link.
pub fn decision(
    conn: &mut Connection,
    key: &str,
    (text, link): (&str, &str),
    now: i64,
) -> Result<String, String> {
    let (text, link) = checked(text, link)?;
    add(conn, key, (&text, &link), (None, None), now)?;
    Ok(format!("{key}: decision kept"))
}

/// Your answer to question `id` of `key`: told to its session, kept with the question, and a decision of the story.
pub fn answer(
    state_dir: &Path,
    conn: &mut Connection,
    (key, id): (&str, &str),
    (text, link): (&str, &str),
    now: i64,
) -> Result<String, String> {
    let (text, link) = checked(text, link)?;
    let mut all = words::questions(conn, key);
    let one = all
        .iter_mut()
        .find(|one| one["id"] == id)
        .ok_or_else(|| format!("{key} has no question {id}"))?;
    let title = one["parts"]["title"].as_str().unwrap_or(id).to_string();
    let said = crate::longanswer::carried(state_dir, key, &format!("answer-{id}.md"), &text)?;
    let told = format!(
        "Your user answered question {id} for the {} ({title}): {said}\nWhere it was decided: {link}\nRead it, then \
         say what you read with `prw decided {key} {id} \"<what you read>\"`.",
        one["for"].as_str().unwrap_or("others")
    );
    // an architect's answer to a review's "against" settles the decision the review found the architecture against
    let settles = one["decision"].as_str().map(String::from);
    one["answer"] = json!({"text": text, "link": link, "at": clock::stamp(now)});
    let sent = work::tell(state_dir, conn, key, &told)
        .map_err(|why| format!("No session of PR Watch's took your answer: {why}"))?;
    words::keep_questions(conn, key, &all)?;
    let from = format!("{key}/{id}");
    add(
        conn,
        key,
        (&text, &link),
        (Some(&from), settles.as_deref()),
        now,
    )?;
    Ok(format!("Sent to {sent}"))
}

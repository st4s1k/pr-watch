//! Where a ticket's work stands, as Jira moves see it: the points reached now, `(key, point, words)`, from the kept
//! read and the PRs' kept pictures. pr: a ticket whose session reported its PR (the step "pr" or after) while a PR is open (or merged). merge: a subtask whose PRs
//! all merged. story: a ticket that is no subtask (a Task under an epic too) whose PRs all merged, and a story each
//! of whose subtasks is done or merged, one at least merged. Nothing under a story that is not yours.
use std::collections::{HashMap, HashSet};

use prw_core::store::Connection;
use prw_core::{door, keep};
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use serde_json::Value;

use crate::flow::TABLE;
use crate::order::ENDED;
use crate::read;

pub const POINTS: [&str; 4] = ["start", "pr", "merge", "story"];
pub const WORDS: [(&str, &str); 4] = [
    ("start", "Its session started"),
    ("pr", "Its PR opened"),
    ("merge", "Its PR merged"),
    ("story", "Its last subtask merged"),
];
const OWN: &str = "Its PR merged";

/// The story a ticket belongs to: its parent, only when the ticket is a real subtask. A Task under an epic is a lone
/// ticket, as in the old app's `search.story`.
pub fn story_of(row: &Value) -> Option<&str> {
    row["parent"]["key"]
        .as_str()
        .filter(|_| row["subtask"] == true)
}

pub fn words(point: &str) -> &'static str {
    WORDS
        .iter()
        .find(|(name, _)| *name == point)
        .map_or("", |(_, said)| said)
}

fn pictures(conn: &Connection) -> Vec<Picture> {
    keep::picture_keys(conn, PR)
        .unwrap_or_default()
        .iter()
        .filter_map(|key| keep::picture(conn, PR, key).ok().flatten())
        .filter_map(|facts| serde_json::from_str(&facts).ok())
        .collect()
}

/// The keys of the stories that are not yours: a story some ticket of yours is a subtask of, that is not itself yours
/// (someone else's, nobody's, or not read). PR Watch writes nothing to them or to their subtasks.
pub fn foreign(read: &Value) -> HashSet<String> {
    let all = read::all(read);
    let yours: HashSet<&str> = all
        .iter()
        .filter(|row| row["mine"] == true)
        .filter_map(|row| row["key"].as_str())
        .collect();
    all.iter()
        .filter(|row| row["mine"] == true)
        .filter_map(|row| story_of(row))
        .filter(|story| !yours.contains(story))
        .map(String::from)
        .collect()
}

/// The ticket's session reported its PR (`step <KEY> pr`, or a step after it). A PR nobody's session opened is no
/// point: the old app wrote nothing to Jira for it.
fn reported(conn: &Connection, key: &str) -> bool {
    door::read(conn, TABLE, key)
        .ok()
        .flatten()
        .is_some_and(|kept| ENDED.contains(&kept.state.as_str()))
}

pub fn found(conn: &Connection, read: &Value) -> Vec<(String, &'static str, String)> {
    let rows: HashMap<&str, &Value> = read::all(read)
        .into_iter()
        .filter_map(|row| Some((row["key"].as_str()?, row)))
        .collect();
    let mut prs: HashMap<String, Vec<Picture>> = HashMap::new();
    for picture in pictures(conn)
        .into_iter()
        .filter(|one| one.mine && !one.ticket.is_empty())
    {
        prs.entry(picture.ticket.clone()).or_default().push(picture);
    }
    let mut keys: Vec<&String> = prs
        .keys()
        .filter(|key| rows.contains_key(key.as_str()))
        .collect();
    keys.sort();
    let mut out = Vec::new();
    let mut merged: HashSet<&str> = HashSet::new();
    for key in &keys {
        let ours = &prs[*key];
        if reported(conn, key) && ours.iter().any(|one| !one.closed || one.merged) {
            out.push(((*key).clone(), "pr", words("pr").to_string()));
        }
        let finished =
            ours.iter().all(|one| one.merged || one.closed) && ours.iter().any(|one| one.merged);
        if finished {
            merged.insert(key.as_str());
            out.push(if story_of(rows[key.as_str()]).is_some() {
                ((*key).clone(), "merge", words("merge").to_string())
            } else {
                ((*key).clone(), "story", OWN.to_string())
            });
        }
    }
    let mut stories: HashMap<&str, Vec<&Value>> = HashMap::new();
    for row in rows.values() {
        if let Some(story) = story_of(row) {
            stories.entry(story).or_default().push(row);
        }
    }
    let mut named: Vec<&&str> = stories.keys().collect();
    named.sort();
    for story in named {
        let subtasks = &stories[*story];
        let yours = rows.get(*story).is_some_and(|row| row["mine"] == true);
        let seen = |one: &&Value| one["key"].as_str().is_some_and(|key| merged.contains(key));
        if yours
            && subtasks.iter().any(seen)
            && subtasks.iter().all(|one| seen(one) || read::done(one))
        {
            out.push(((*story).to_string(), "story", words("story").to_string()));
        }
    }
    out
}

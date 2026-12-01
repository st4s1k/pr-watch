use prw_core::wire::Reply;
use std::fmt::Write as _;

use crate::{failure, JiraTracker, Tracker, Word};

pub(crate) struct Transition<'a> {
    tracker: &'a dyn Tracker,
    key: &'a str,
}

impl Transition<'_> {
    pub(crate) fn run(word: &Word, key: &str, id: Option<&str>) -> Reply {
        let jira = word.open()?;
        Transition {
            tracker: &JiraTracker::of(&jira),
            key,
        }
        .moves(id)
    }

    fn moves(&self, id: Option<&str>) -> Reply {
        let (tracker, key) = (self.tracker, self.key);
        let mut out = String::new();
        if let Some(id) = id {
            tracker.move_to(key, id).map_err(failure)?;
            out.push_str("applied 204\n");
        }
        let issue = tracker.story(key, "status").map_err(failure)?;
        let _ = writeln!(
            out,
            "{key} status: {}",
            issue["fields"]["status"]["name"].as_str().unwrap_or("")
        );
        let moves = tracker.transitions(key).map_err(failure)?;
        for one in moves["transitions"].as_array().into_iter().flatten() {
            let _ = writeln!(
                out,
                "  {}: {} -> {}",
                one["id"].as_str().unwrap_or(""),
                one["name"].as_str().unwrap_or(""),
                one["to"]["name"].as_str().unwrap_or("")
            );
        }
        Ok(out)
    }
}

#[cfg(test)]
#[path = "tests/transition.rs"]
mod tests;

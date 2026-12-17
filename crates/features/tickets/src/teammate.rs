use std::collections::HashMap;

use prw_store::claimed::story_in;
use prw_store::store::Db;
use serde_json::Value;

use crate::read::{self, Read};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TeammateWait {
    pub(crate) key: String,
    pub(crate) assignee: String,
    pub(crate) status: String,
    pub(crate) url: String,
    pub(crate) more: usize,
}

fn key_order(key: &str) -> (&str, u64, &str) {
    match key.rsplit_once('-') {
        Some((prefix, num)) => match num.parse::<u64>() {
            Ok(n) => (prefix, n, key),
            Err(_) => (key, 0, key),
        },
        None => (key, 0, key),
    }
}

impl TeammateWait {
    pub(crate) fn of(conn: &Db, story: &str) -> Option<Self> {
        let kept = Read::kept(conn);
        let rows = read::all(&kept);
        Self::in_rows(&rows, story)
    }

    fn from_open(mut open: Vec<&Value>) -> Option<Self> {
        open.sort_by(|a, b| {
            let ka = a["key"].as_str().unwrap_or("");
            let kb = b["key"].as_str().unwrap_or("");
            key_order(ka).cmp(&key_order(kb))
        });
        let first = open.first()?;
        Some(Self {
            key: first["key"].as_str().unwrap_or("").to_string(),
            assignee: first["assignee"].as_str().unwrap_or("").trim().to_string(),
            status: first["status"].as_str().unwrap_or("").trim().to_string(),
            url: first["url"].as_str().unwrap_or("").to_string(),
            more: open.len().saturating_sub(1),
        })
    }

    pub(crate) fn by_story(rows: &[&Value]) -> HashMap<String, Self> {
        let mut grouped: HashMap<&str, Vec<&Value>> = HashMap::new();
        for &row in rows {
            if read::done(row) || row["mine"] == true {
                continue;
            }
            if !row["assignee"]
                .as_str()
                .is_some_and(|name| !name.trim().is_empty())
            {
                continue;
            }
            if let Some(story) = story_in(row) {
                grouped.entry(story).or_default().push(row);
            }
        }
        grouped
            .into_iter()
            .filter_map(|(story, open)| Self::from_open(open).map(|wait| (story.to_string(), wait)))
            .collect()
    }

    pub(crate) fn in_rows(rows: &[&Value], story: &str) -> Option<Self> {
        let open: Vec<&Value> = rows
            .iter()
            .copied()
            .filter(|row| story_in(row) == Some(story))
            .filter(|row| !read::done(row))
            .filter(|row| row["mine"] != true)
            .filter(|row| {
                row["assignee"]
                    .as_str()
                    .is_some_and(|name| !name.trim().is_empty())
            })
            .collect();
        Self::from_open(open)
    }

    pub(crate) fn text(&self) -> String {
        let base = if self.status.is_empty() {
            format!("Waits on {}: {}", self.assignee, self.key)
        } else {
            format!("Waits on {}: {}, {}", self.assignee, self.key, self.status)
        };
        match self.more {
            0 => base,
            more => format!("{base} and {more} more"),
        }
    }
}

#[cfg(test)]
#[path = "tests/teammate.rs"]
mod tests;

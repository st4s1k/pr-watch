use std::collections::HashSet;

#[cfg(test)]
use std::cell::Cell;

use prw_core::jira::ticket::{LinkSide, Sprint, Ticket};
use prw_core::jira::Fail;
use prw_core::log::OrLog;
use prw_core::ticketboard::{RoundMe, TicketBoard};
use prw_store::keep;
use prw_store::store::Db;
use prw_types::{clock, TicketKey};

use crate::testing::Testing;
use serde_json::{json, Value};

pub const KEY: &str = prw_store::claimed::READ;
pub const DONE: &str = "done";
pub const TODO: &str = "new";
pub const PROGRESS: &str = "indeterminate";

fn shaped(sprint: &Sprint, state: &str) -> Value {
    let end = if state == "closed" {
        sprint
            .complete_date
            .as_deref()
            .or(sprint.end_date.as_deref())
    } else {
        sprint.end_date.as_deref()
    };
    json!({
        "id": sprint.id,
        "name": sprint.name,
        "state": state,
        "start": sprint.start_date,
        "end": end
    })
}

pub(crate) fn sprint(values: &[Sprint]) -> Option<Value> {
    for (state, end) in [("active", true), ("future", false)] {
        let mut found: Vec<&Sprint> = values.iter().filter(|one| one.state == state).collect();
        found.sort_by_key(|one| {
            let date = if end {
                one.end_date.as_deref()
            } else {
                one.start_date.as_deref()
            };
            date.unwrap_or("9999").to_string()
        });
        if let Some(first) = found.first() {
            return Some(shaped(first, state));
        }
    }
    None
}

fn past(values: &[Sprint]) -> Option<Value> {
    values
        .iter()
        .filter(|one| one.state == "closed")
        .map(|one| shaped(one, "closed"))
        .max_by_key(|one| one["end"].as_str().unwrap_or("").to_string())
}

const NEEDS_FIRST: [(LinkSide, &str); 2] = [
    (LinkSide::Inward, "is blocked by"),
    (LinkSide::Outward, "depends on"),
];

fn blocked_by(site: &str, ticket: &Ticket) -> Vec<Value> {
    ticket
        .links
        .iter()
        .filter(|link| link.status_category != DONE)
        .filter_map(|link| {
            NEEDS_FIRST.iter().find_map(|(side, words)| {
                (link.side == *side && link.relation.eq_ignore_ascii_case(words)).then(|| {
                    json!({"key": link.key, "word": words.strip_prefix("is ").unwrap_or(words),
                        "status": link.status, "url": format!("{site}/browse/{}", link.key)})
                })
            })
        })
        .collect()
}

pub fn blockers(row: &Value) -> impl Iterator<Item = &str> {
    row["blockedBy"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| one.as_str().or_else(|| one["key"].as_str()))
}

fn row(site: &str, ticket: &Ticket, me: Option<&prw_types::AccountId>) -> Value {
    let sprints = ticket.sprints.as_deref().unwrap_or(&[]);
    let parent = ticket
        .parent
        .as_ref()
        .map(|parent| json!({"key": parent.key, "title": parent.summary}));
    let assignee = ticket.assignee.as_ref();
    json!({
        "key": ticket.key,
        "title": ticket.summary,
        "url": format!("{site}/browse/{}", ticket.key),
        "status": ticket.status.name,
        "category": ticket.status.category,
        "type": ticket.issue_type.name,
        "subtask": ticket.issue_type.subtask,
        "priority": ticket.priority,
        "points": ticket.points,
        "parent": parent,
        "sprint": sprint(sprints),
        "past": past(sprints),
        "assignee": assignee.map_or("", |one| one.display_name.as_str()),
        "updated": ticket.updated,
        "mine": assignee.is_some_and(|one| me.is_some_and(|me_id| one.account_id.as_ref() == Some(me_id))),
        "blockedBy": blocked_by(site, ticket),
        "descriptionDoc": ticket.description,
        "components": ticket.components,
    })
}

#[cfg(test)]
thread_local! {
    static KEPT_PARSES: Cell<usize> = const { Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn reset_kept_parses() {
    KEPT_PARSES.set(0);
}

#[cfg(test)]
pub(crate) fn kept_parses() -> usize {
    KEPT_PARSES.get()
}

#[cfg(test)]
thread_local! {
    static KEY_LOOKUPS: Cell<usize> = const { Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn reset_key_lookups() {
    KEY_LOOKUPS.set(0);
}

#[cfg(test)]
pub(crate) fn key_lookups() -> usize {
    KEY_LOOKUPS.get()
}

#[cfg(test)]
thread_local! {
    static ROW_SCANS: Cell<usize> = const { Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn reset_row_scans() {
    ROW_SCANS.set(0);
}

#[cfg(test)]
pub(crate) fn row_scans() -> usize {
    ROW_SCANS.get()
}

pub struct Read;

impl Read {
    pub fn fetch(
        board: &dyn TicketBoard,
        kept: &Value,
        now: i64,
        testing: &Testing,
    ) -> Result<Value, Fail> {
        Self::fetch_with(board, kept, now, testing, None)
    }

    pub fn fetch_with(
        board: &dyn TicketBoard,
        kept: &Value,
        now: i64,
        testing: &Testing,
        me: Option<&RoundMe>,
    ) -> Result<Value, Fail> {
        let me = match me {
            Some(cached) => cached.get(board)?,
            None => board.me()?,
        };
        let me_id = me.account_id.as_ref();
        let site = board.site();
        let list = board.my_tickets(testing)?;
        let mine: Vec<Value> = list
            .tickets
            .iter()
            .map(|ticket| {
                let mut one = row(&site, ticket, me_id);
                let tested = testing.iter().any(|name| one["status"] == name.as_str());
                one["mine"] = json!(one["mine"] == true || tested);
                one
            })
            .collect();
        let parents = Self::parents_of(&mine);
        let family = if parents.is_empty() {
            Vec::new()
        } else {
            Self::family_of(&site, me_id, &mine, &board.subtasks_of(&parents)?)
        };
        let had = kept["rows"].as_array().map_or(0, Vec::len);
        if had > 0 && mine.is_empty() {
            return Err(Fail::Failed {
                status: None,
                line: format!("Jira answered with no tickets, after a read of {had}"),
            });
        }
        Ok(json!({
            "site": site,
            "at": clock::stamp(now),
            "me": me.display_name,
            "meId": me_id.map_or("", prw_types::AccountId::as_str),
            "rows": mine,
            "family": family,
            "sprints": list.has_sprints,
            "points": list.has_points
        }))
    }

    fn parents_of(mine: &[Value]) -> Vec<TicketKey> {
        let mut parents: Vec<TicketKey> = Vec::new();
        let mut seen: HashSet<TicketKey> = HashSet::new();
        for one in mine {
            if one["category"] == DONE {
                continue;
            }
            let key = if one["subtask"] == false {
                one["key"].as_str()
            } else {
                prw_store::claimed::story_in(one)
            };
            if let Some(parsed) = key.and_then(|key| key.parse::<TicketKey>().ok()) {
                #[cfg(test)]
                KEY_LOOKUPS.set(KEY_LOOKUPS.get() + 1);
                if seen.insert(parsed.clone()) {
                    parents.push(parsed);
                }
            }
        }
        parents
    }

    fn family_of(
        site: &str,
        me_id: Option<&prw_types::AccountId>,
        mine: &[Value],
        found: &[Ticket],
    ) -> Vec<Value> {
        let have: HashSet<&str> = mine
            .iter()
            .filter_map(|one| {
                #[cfg(test)]
                KEY_LOOKUPS.set(KEY_LOOKUPS.get() + 1);
                one["key"].as_str()
            })
            .collect();
        found
            .iter()
            .map(|ticket| row(site, ticket, me_id))
            .filter(|one| {
                #[cfg(test)]
                KEY_LOOKUPS.set(KEY_LOOKUPS.get() + 1);
                !one["key"].as_str().is_some_and(|key| have.contains(key))
            })
            .collect()
    }

    pub fn kept(conn: &Db) -> Value {
        keep::Keep::on(conn)
            .serve_get(KEY)
            .ok()
            .flatten()
            .and_then(|text| {
                #[cfg(test)]
                KEPT_PARSES.set(KEPT_PARSES.get() + 1);
                serde_json::from_str(&text).ok()
            })
            .unwrap_or_else(|| json!({}))
    }

    pub fn keep(conn: &mut Db, read: &Value) {
        prw_store::claimed::Claims(conn)
            .keep_read(read)
            .or_log("ticket read");
    }
}

pub fn all(read: &Value) -> Vec<&Value> {
    #[cfg(test)]
    ROW_SCANS.set(ROW_SCANS.get() + 1);
    prw_store::claimed::rows(read).collect()
}

pub fn done(row: &Value) -> bool {
    row["category"] == DONE
}

#[cfg(test)]
#[path = "tests/read.rs"]
mod tests;

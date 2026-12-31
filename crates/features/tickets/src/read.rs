use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

#[cfg(test)]
use std::cell::Cell;

use prw_core::jira::ticket::{LinkSide, Sprint, Ticket};
use prw_core::jira::Fail;
use prw_core::log::OrLog;
use prw_core::ticketboard::{RoundMe, TicketBoard};
use prw_store::claimed::ReadHead;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::{clock, AccountId, TicketKey};

use crate::testing::Testing;
use serde_json::{json, Value};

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

fn blocker_links<'a>(
    site: &'a str,
    ticket: &'a Ticket,
) -> impl Iterator<Item = (bool, Value)> + 'a {
    ticket.links.iter().filter_map(move |link| {
        NEEDS_FIRST.iter().find_map(|(side, words)| {
            (link.side == *side && link.relation.eq_ignore_ascii_case(words)).then(|| {
                let one = json!({"key": link.key, "word": words.strip_prefix("is ").unwrap_or(words),
                    "status": link.status, "url": format!("{site}/browse/{}", link.key)});
                (link.status_category == DONE, one)
            })
        })
    })
}

fn blocked_by(site: &str, ticket: &Ticket) -> Vec<Value> {
    blocker_links(site, ticket)
        .filter(|(done, _)| !done)
        .map(|(_, one)| one)
        .collect()
}

fn every_blocker(site: &str, ticket: &Ticket) -> Vec<Value> {
    blocker_links(site, ticket)
        .map(|(done, mut one)| {
            one["done"] = json!(done);
            one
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

pub(crate) fn assigned_to(ticket: &Ticket, me: Option<&AccountId>) -> bool {
    ticket
        .assignee
        .as_ref()
        .is_some_and(|one| me.is_some_and(|me_id| one.account_id.as_ref() == Some(me_id)))
}

fn row(site: &str, ticket: Ticket, me: Option<&AccountId>) -> Value {
    let url = format!("{site}/browse/{}", ticket.key);
    let sprints = ticket.sprints.as_deref().unwrap_or(&[]);
    let active_sprint = sprint(sprints);
    let past_sprint = past(sprints);
    let blocked = blocked_by(site, &ticket);
    let every = every_blocker(site, &ticket);
    let mine = assigned_to(&ticket, me);
    let assignee = ticket
        .assignee
        .map_or_else(String::new, |one| one.display_name);
    let parent = ticket
        .parent
        .map(|parent| json!({"key": parent.key, "title": parent.summary}));
    let mut one = json!({
        "key": ticket.key,
        "title": ticket.summary,
        "url": url,
        "status": ticket.status.name,
        "category": ticket.status.category,
        "type": ticket.issue_type.name,
        "subtask": ticket.issue_type.subtask,
        "priority": ticket.priority,
        "points": ticket.points,
        "assignee": assignee,
        "updated": ticket.updated,
        "mine": mine,
        "flagged": ticket.flagged,
        "components": ticket.components,
    });
    one["parent"] = parent.unwrap_or_default();
    one["sprint"] = active_sprint.unwrap_or_default();
    one["past"] = past_sprint.unwrap_or_default();
    one["blockedBy"] = Value::Array(blocked);
    if !every.is_empty() {
        one["blockerLinks"] = Value::Array(every);
    }
    one["descriptionDoc"] = ticket.description;
    one
}

#[cfg(test)]
pub(crate) fn reset_kept_parses() {
    prw_store::claimed::reset_read_parses();
}

#[cfg(test)]
pub(crate) fn kept_parses() -> usize {
    prw_store::claimed::read_parses()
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

#[cfg(test)]
thread_local! {
    static DESCRIPTION_COPIES: Cell<usize> = const { Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn reset_description_copies() {
    DESCRIPTION_COPIES.set(0);
}

#[cfg(test)]
pub(crate) fn description_copies() -> usize {
    DESCRIPTION_COPIES.get()
}

enum KeptDescriptions<'a> {
    Owned(HashMap<String, (String, Value)>),
    Shared {
        read: &'a Value,
        map: HashMap<&'a str, (&'a str, &'a Value)>,
    },
}

impl<'a> KeptDescriptions<'a> {
    fn from_slot(slot: &'a mut Result<Value, Arc<Value>>) -> Self {
        match slot {
            Ok(owned) => {
                let mut map = HashMap::new();
                for section in ["rows", "family"] {
                    let Some(rows) = owned.get_mut(section).and_then(Value::as_array_mut) else {
                        continue;
                    };
                    for row in rows {
                        let key = row["key"].as_str().unwrap_or("");
                        let updated = row["updated"].as_str().unwrap_or("");
                        if key.is_empty() || updated.is_empty() || Self::unread(row) {
                            continue;
                        }
                        let key = key.to_string();
                        let updated = updated.to_string();
                        let desc = row
                            .get_mut("descriptionDoc")
                            .map_or(Value::Null, Value::take);
                        map.entry(key).or_insert((updated, desc));
                    }
                }
                Self::Owned(map)
            }
            Err(shared) => {
                let mut map = HashMap::new();
                for row in prw_store::claimed::rows(shared) {
                    let Some(key) = row["key"].as_str().filter(|one| !one.is_empty()) else {
                        continue;
                    };
                    let Some(updated) = row["updated"].as_str().filter(|one| !one.is_empty())
                    else {
                        continue;
                    };
                    if Self::unread(row) {
                        continue;
                    }
                    map.entry(key).or_insert((updated, &row["descriptionDoc"]));
                }
                Self::Shared { read: shared, map }
            }
        }
    }

    fn unread(row: &Value) -> bool {
        row["descriptionDoc"].is_null() && row["descriptionEmpty"] != true
    }

    fn are_of_the_same_tickets(&self, mine: &[Value], family: &[Value]) -> bool {
        let Self::Shared { read, .. } = self else {
            return false;
        };
        [("rows", mine), ("family", family)]
            .iter()
            .all(|(section, found)| {
                read[*section].as_array().is_some_and(|kept| {
                    kept.len() == found.len()
                        && kept
                            .iter()
                            .zip(*found)
                            .all(|(kept, found)| self.fills_to(found, kept))
                })
            })
    }

    fn fills_to(&self, found: &Value, kept: &Value) -> bool {
        if !found["descriptionDoc"].is_null() {
            return found == kept;
        }
        let (Self::Shared { map, .. }, Some(found), Some(fields), Some(desc)) = (
            self,
            found.as_object(),
            kept.as_object(),
            kept.get("descriptionDoc"),
        ) else {
            return false;
        };
        let reused = kept["key"]
            .as_str()
            .and_then(|key| map.get(key))
            .is_some_and(|(_, one)| std::ptr::eq(*one, desc));
        let marks = usize::from(desc.is_null());
        reused
            && fields.len() == found.len() + marks
            && (marks == 0 || kept["descriptionEmpty"] == true)
            && found
                .iter()
                .all(|(name, value)| name == "descriptionDoc" || fields.get(name) == Some(value))
    }

    fn take_if_same(&mut self, key: &str, updated: &str) -> Option<Value> {
        if updated.is_empty() {
            return None;
        }
        match self {
            Self::Owned(map) => {
                let matches = map.get(key).is_some_and(|(kept, _)| kept == updated);
                matches
                    .then(|| map.remove(key).map(|(_, desc)| desc))
                    .flatten()
            }
            Self::Shared { map, .. } => {
                map.get(key)
                    .filter(|(kept, _)| *kept == updated)
                    .map(|(_, desc)| {
                        #[cfg(test)]
                        DESCRIPTION_COPIES.set(DESCRIPTION_COPIES.get() + 1);
                        (*desc).clone()
                    })
            }
        }
    }
}

pub enum TicketsRead {
    New(Value),
    Same { kept: Arc<Value>, head: ReadHead },
}

impl TicketsRead {
    pub fn tickets(&self) -> &Value {
        match self {
            Self::New(read) => read,
            Self::Same { kept, .. } => kept,
        }
    }

    pub fn whole(self) -> Value {
        match self {
            Self::New(read) => read,
            Self::Same { kept, head } => head.over((*kept).clone()),
        }
    }

    pub fn keep(self, conn: &mut Db) -> Arc<Value> {
        match self {
            Self::New(read) => {
                let read = Arc::new(read);
                Read::keep(conn, Arc::clone(&read));
                read
            }
            Self::Same { kept, head } => {
                let (read, done) = prw_store::claimed::Claims(conn).keep_same(kept, head);
                done.or_log("ticket read");
                read
            }
        }
    }
}

const EMPTY_ANSWER: &str = "Jira answered with no tickets, after a read of ";
const EMPTY_ANSWERS_TO_BELIEVE: u64 = 3;
pub(crate) const EMPTY_SECONDS_TO_BELIEVE: i64 = 15 * 60;
const EMPTY_READS: &str = "emptyReads";
const EMPTY_SINCE: &str = "emptySince";

pub struct Read;

impl Read {
    fn empty_answer(had: usize) -> Fail {
        Fail::Failed {
            status: None,
            line: format!("{EMPTY_ANSWER}{had}"),
        }
    }

    pub(crate) fn is_empty_answer(fail: &Fail) -> bool {
        matches!(fail, Fail::Failed { status: None, line } if line.starts_with(EMPTY_ANSWER))
    }

    pub(crate) fn last_was_empty(kept: &Value) -> bool {
        kept["failedAt"].is_string() && !kept[EMPTY_READS].is_null()
    }

    fn empty_row(kept: &Value, now: i64) -> (u64, i64) {
        match (kept[EMPTY_READS].as_u64(), kept[EMPTY_SINCE].as_i64()) {
            (Some(count), Some(since)) if since <= now => (count, since),
            _ => (0, now),
        }
    }

    fn believes_empty(kept: &Value, now: i64) -> bool {
        let (count, since) = Self::empty_row(kept, now);
        count + 1 >= EMPTY_ANSWERS_TO_BELIEVE && now - since >= EMPTY_SECONDS_TO_BELIEVE
    }

    pub(crate) fn mark_empty_row(kept: &mut Value, fail: &Fail, now: i64) {
        if Self::is_empty_answer(fail) {
            let (count, since) = Self::empty_row(kept, now);
            kept[EMPTY_READS] = json!(count + 1);
            kept[EMPTY_SINCE] = json!(since);
        } else if let Some(fields) = kept.as_object_mut() {
            fields.remove(EMPTY_READS);
            fields.remove(EMPTY_SINCE);
        }
    }

    pub fn fetch(
        board: &dyn TicketBoard,
        kept: Arc<Value>,
        now: i64,
        testing: &Testing,
    ) -> Result<Value, Fail> {
        Ok(Self::fetch_with(board, kept, now, testing, None)?.whole())
    }

    pub fn fetch_with(
        board: &dyn TicketBoard,
        kept: Arc<Value>,
        now: i64,
        testing: &Testing,
        me: Option<&RoundMe>,
    ) -> Result<TicketsRead, Fail> {
        let site = board.site();
        let other_site = kept["site"].as_str().is_some_and(|one| one != site);
        let kept = if other_site { Self::empty() } else { kept };
        let mut kept_slot = Arc::try_unwrap(kept);
        let before: &Value = match &kept_slot {
            Ok(one) => one,
            Err(shared) => shared,
        };
        let had = before["rows"].as_array().map_or(0, Vec::len);
        let believed = Self::believes_empty(before, now);
        let me = match me {
            Some(cached) => cached.get(board)?,
            None => board.me()?,
        };
        let me_id = me.account_id.as_ref();
        let list = board.my_tickets(testing)?;
        let mut mine: Vec<Value> = list
            .tickets
            .into_iter()
            .map(|ticket| {
                let mut one = row(&site, ticket, me_id);
                let tested = testing.iter().any(|name| one["status"] == name.as_str());
                one["mine"] = json!(one["mine"] == true || tested);
                one
            })
            .collect();
        let parents = Self::parents_of(&mine);
        let mut family = if parents.is_empty() {
            Vec::new()
        } else {
            Self::family_of(&site, me_id, &mine, board.subtasks_of(&parents)?)
        };
        if had > 0 && mine.is_empty() && !believed {
            return Err(Self::empty_answer(had));
        }
        let mut read = json!({
            "site": site,
            "at": clock::stamp(now),
            "me": me.display_name,
            "meId": me_id.map_or("", AccountId::as_str),
            "sprints": list.has_sprints
        });
        let mut kept_descs = KeptDescriptions::from_slot(&mut kept_slot);
        if kept_descs.are_of_the_same_tickets(&mine, &family) {
            return Ok(TicketsRead::Same {
                kept: kept_slot.map_or_else(|shared| shared, Arc::new),
                head: ReadHead::of(&read),
            });
        }
        Self::fill_descriptions(board, &mut kept_descs, &mut mine, &mut family)?;
        read["rows"] = Value::Array(mine);
        read["family"] = Value::Array(family);
        Ok(TicketsRead::New(read))
    }

    fn fill_descriptions(
        board: &dyn TicketBoard,
        kept: &mut KeptDescriptions<'_>,
        mine: &mut [Value],
        family: &mut [Value],
    ) -> Result<(), Fail> {
        let mut needed: Vec<TicketKey> = Vec::new();
        let mut seen: HashSet<TicketKey> = HashSet::new();
        for row in mine.iter_mut().chain(family.iter_mut()) {
            if !row["descriptionDoc"].is_null() {
                continue;
            }
            let key = row["key"].as_str().unwrap_or("");
            let updated = row["updated"].as_str().unwrap_or("");
            if let Some(desc) = kept.take_if_same(key, updated) {
                Self::put_description(row, desc);
            } else if let Ok(parsed) = key.parse::<TicketKey>() {
                if seen.insert(parsed.clone()) {
                    needed.push(parsed);
                }
            }
        }
        if needed.is_empty() {
            return Ok(());
        }
        let mut fetched = board.descriptions(&needed)?;
        for row in mine.iter_mut().chain(family.iter_mut()) {
            if !row["descriptionDoc"].is_null() {
                continue;
            }
            if let Some(parsed) = row["key"]
                .as_str()
                .and_then(|one| one.parse::<TicketKey>().ok())
            {
                if let Some(desc) = fetched.remove(&parsed) {
                    Self::put_description(row, desc);
                }
            }
        }
        Ok(())
    }

    fn put_description(row: &mut Value, desc: Value) {
        if desc.is_null() {
            row["descriptionEmpty"] = Value::Bool(true);
        }
        row["descriptionDoc"] = desc;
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
        me_id: Option<&AccountId>,
        mine: &[Value],
        found: Vec<Ticket>,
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
            .into_iter()
            .filter(|ticket| {
                #[cfg(test)]
                KEY_LOOKUPS.set(KEY_LOOKUPS.get() + 1);
                !have.contains(ticket.key.as_str())
            })
            .map(|ticket| row(site, ticket, me_id))
            .collect()
    }

    pub(crate) fn empty() -> Arc<Value> {
        static EMPTY: OnceLock<Arc<Value>> = OnceLock::new();
        Arc::clone(EMPTY.get_or_init(|| Arc::new(json!({}))))
    }

    pub(crate) fn failure_at(kept: &Value, site: &str) -> Arc<Value> {
        if kept["failedSite"] != site {
            return Self::empty();
        }
        Arc::new(json!({"failedAt": kept["failedAt"], "refused": kept["refused"]}))
    }

    pub fn kept(conn: &Db) -> Arc<Value> {
        prw_store::claimed::Claims(conn)
            .read()
            .unwrap_or_else(Self::empty)
    }

    pub(crate) fn blocked(row: &Value) -> bool {
        blockers(row).next().is_some() || held_in_jira(row)
    }

    pub fn kept_checked(conn: &Db) -> Result<Arc<Value>, Failure> {
        Ok(prw_store::claimed::Claims(conn)
            .read_checked()?
            .unwrap_or_else(Self::empty))
    }

    pub fn keep(conn: &mut Db, read: Arc<Value>) {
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

pub(crate) fn yours(rows: &[&Value], key: &str) -> bool {
    rows.iter()
        .any(|row| row["key"] == key && row["mine"] == true)
}

pub fn done(row: &Value) -> bool {
    row["category"] == DONE
}

pub fn is_jira_blocked_status(row: &Value) -> bool {
    row["status"]
        .as_str()
        .is_some_and(|name| name.trim().eq_ignore_ascii_case("blocked"))
}

pub fn held_in_jira(row: &Value) -> bool {
    is_jira_blocked_status(row) || row["flagged"] == true
}

#[cfg(test)]
#[path = "tests/read.rs"]
mod tests;

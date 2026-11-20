//! Your Jira tickets, read at each check and kept whole in `pr-watch.db` (`tickets-read`): every issue assigned to you,
//! done or not, in Jira's rank, then the subtasks of your open tickets whoever's. Each issue is one row of facts; the
//! tab's words are view.rs's.
use prw_core::jira::{Fail, Jira};
use prw_core::store::Connection;
use prw_core::{clock, keep};

use crate::testing::Testing;
use serde_json::{json, Value};

pub const KEY: &str = prw_core::claimed::READ;
const BASE: [&str; 10] = [
    "summary",
    "status",
    "issuetype",
    "priority",
    "parent",
    "issuelinks",
    "components",
    "description",
    "assignee",
    "updated",
];
const PAGES: usize = 50;
const CHUNK: usize = 100;
pub const DONE: &str = "done";
pub const TODO: &str = "new";
pub const PROGRESS: &str = "indeterminate";

/// The fields this site names Sprint and story points.
pub struct Ids {
    sprint: Option<String>,
    points: Vec<String>,
}

impl Ids {
    fn of(jira: &Jira) -> Ids {
        let listed = jira.get("/rest/api/3/field").unwrap_or(Value::Null);
        let named = |wanted: &[&str]| -> Vec<String> {
            listed
                .as_array()
                .into_iter()
                .flatten()
                .filter(|field| wanted.contains(&field["name"].as_str().unwrap_or("")))
                .filter_map(|field| field["id"].as_str().map(String::from))
                .collect()
        };
        Ids {
            sprint: named(&["Sprint"]).into_iter().next(),
            points: named(&["Story Points", "Story point estimate"]),
        }
    }

    /// Every issue of `jql`, page by page, cut at PAGES pages. A page with no list of issues is a failed read, never "no
    /// issues".
    fn issues(&self, jira: &Jira, jql: &str) -> Result<Vec<Value>, Fail> {
        let mut fields: Vec<String> = BASE.iter().map(|name| name.to_string()).collect();
        fields.extend(self.sprint.clone());
        fields.extend(self.points.clone());
        let (mut found, mut token) = (Vec::new(), None::<String>);
        for _ in 0..PAGES {
            let mut body = json!({"jql": jql, "fields": fields, "maxResults": 100});
            if let Some(token) = &token {
                body["nextPageToken"] = json!(token);
            }
            let page = jira.search(&body)?;
            let listed = page["issues"].as_array().ok_or_else(|| Fail::Failed {
                status: None,
                line: "Jira's search answered with no list of issues".into(),
            })?;
            found.extend(listed.iter().cloned());
            token = page["nextPageToken"].as_str().map(String::from);
            if page["isLast"].as_bool().unwrap_or(false) || token.is_none() {
                break;
            }
        }
        Ok(found)
    }

    /// The id of the field this site names Sprint.
    pub(crate) fn sprint_field(jira: &Jira) -> Option<String> {
        Self::of(jira).sprint
    }
}

fn shaped(sprint: &Value, state: &str) -> Value {
    let end = if state == "closed" {
        sprint["completeDate"]
            .as_str()
            .or(sprint["endDate"].as_str())
    } else {
        sprint["endDate"].as_str()
    };
    json!({"id": sprint["id"], "name": sprint["name"].as_str().unwrap_or(""), "state": state,
        "start": sprint["startDate"], "end": end})
}

/// The sprint a ticket counts in: an active one (ends first), else the next future one.
pub(crate) fn sprint(values: &[Value]) -> Option<Value> {
    for (state, by) in [("active", "endDate"), ("future", "startDate")] {
        let mut found: Vec<&Value> = values.iter().filter(|one| one["state"] == state).collect();
        found.sort_by_key(|one| one[by].as_str().unwrap_or("9999").to_string());
        if let Some(first) = found.first() {
            return Some(shaped(first, state));
        }
    }
    None
}

/// The last closed sprint a ticket was in: where its Done shows.
fn past(values: &[Value]) -> Option<Value> {
    values
        .iter()
        .filter(|one| one["state"] == "closed")
        .map(|one| shaped(one, "closed"))
        .max_by_key(|one| one["end"].as_str().unwrap_or("").to_string())
}

/// The side of a link the other ticket is on, and Jira's words there, for each kind that says this one needs it first.
const NEEDS_FIRST: [(&str, &str); 2] = [("inward", "is blocked by"), ("outward", "depends on")];

/// The keys of the tickets not Done that the links say this one needs first ("is blocked by" and "depends on").
fn blocked_by(fields: &Value) -> Vec<&str> {
    fields["issuelinks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|link| {
            NEEDS_FIRST.iter().find_map(|(side, words)| {
                let other = &link[format!("{side}Issue")];
                (link["type"][side]
                    .as_str()
                    .is_some_and(|said| said.eq_ignore_ascii_case(words))
                    && other["fields"]["status"]["statusCategory"]["key"] != DONE)
                    .then(|| other["key"].as_str())?
            })
        })
        .collect()
}

fn row(site: &str, issue: &Value, ids: &Ids, me: &str) -> Value {
    let fields = &issue["fields"];
    let key = issue["key"].as_str().unwrap_or("");
    let sprints: Vec<Value> = ids
        .sprint
        .as_ref()
        .and_then(|id| fields[id.as_str()].as_array().cloned())
        .unwrap_or_default();
    let points = ids
        .points
        .iter()
        .find_map(|id| fields[id.as_str()].as_f64());
    let parent = fields["parent"]["key"].as_str().map(|parent| {
        json!({"key": parent, "title": fields["parent"]["fields"]["summary"].as_str().unwrap_or("")})
    });
    let assignee = &fields["assignee"];
    json!({
        "key": key, "title": fields["summary"].as_str().unwrap_or(""), "url": format!("{site}/browse/{key}"),
        "status": fields["status"]["name"].as_str().unwrap_or(""),
        "category": fields["status"]["statusCategory"]["key"].as_str().unwrap_or(""),
        "type": fields["issuetype"]["name"].as_str().unwrap_or(""),
        "subtask": fields["issuetype"]["subtask"].as_bool().unwrap_or(false),
        "priority": fields["priority"]["name"].as_str().unwrap_or(""),
        "points": points, "parent": parent, "sprint": sprint(&sprints), "past": past(&sprints),
        "assignee": assignee["displayName"].as_str().unwrap_or(""), "updated": fields["updated"].as_str().unwrap_or(""),
        "mine": assignee["accountId"].as_str() == Some(me) && !me.is_empty(),
        "blockedBy": blocked_by(fields),
        "descriptionDoc": fields["description"],
        "components": fields["components"].as_array().map(|list| list.iter().filter_map(|one| one["name"].as_str()).collect::<Vec<_>>()),
    })
}

/// The kept read of your Jira tickets: fetched from Jira, kept and read back.
pub struct Read;

impl Read {
    /// Jira's answer as the kept read: your rows, and the family: the subtasks of your open tickets, whoever's.
    /// `testing`: the statuses of testing (`Testing::read`): a ticket of yours in one stays yours whoever has it now.
    /// `kept`: the kept read: an answer with no ticket after one that has some is a failed read, so one empty answer
    /// never replaces your tickets (2026-11-12: a check read 0 tickets between two that read 139, with no failure).
    pub fn fetch(jira: &Jira, kept: &Value, now: i64, testing: &Testing) -> Result<Value, Fail> {
        let me = jira.get("/rest/api/3/myself")?;
        let me_id = me["accountId"].as_str().unwrap_or("");
        let ids = Ids::of(jira);
        let site = jira.site();
        let mine: Vec<Value> = ids
            .issues(jira, &testing.jql())?
            .iter()
            .map(|issue| {
                let mut one = row(site, issue, &ids, me_id);
                let tested = testing.iter().any(|name| one["status"] == name.as_str());
                one["mine"] = json!(one["mine"] == true || tested); // the search found it: you had it
                one
            })
            .collect();
        let parents: Vec<&str> = mine
            .iter()
            .filter(|one| one["category"] != DONE && one["subtask"] == false)
            .filter_map(|one| one["key"].as_str())
            .collect();
        let mut family = Vec::new();
        for chunk in parents.chunks(CHUNK) {
            let jql = format!(
                "parent in ({}) AND issuetype in subTaskIssueTypes() ORDER BY Rank ASC",
                chunk.join(", ")
            );
            for issue in ids.issues(jira, &jql)? {
                let one = row(site, &issue, &ids, me_id);
                if !mine.iter().any(|have| have["key"] == one["key"]) {
                    family.push(one);
                }
            }
        }
        let had = kept["rows"].as_array().map_or(0, Vec::len);
        if had > 0 && mine.is_empty() {
            return Err(Fail::Failed {
                status: None,
                line: format!("Jira answered with no tickets, after a read of {had}"),
            });
        }
        Ok(
            json!({"site": site, "at": clock::stamp(now), "me": me["displayName"].as_str().unwrap_or(""),
            "meId": me_id, "rows": mine, "family": family, "sprints": ids.sprint.is_some(), "points": !ids.points.is_empty()}),
        )
    }

    /// The kept read, `{}` before the first.
    pub fn kept(conn: &Connection) -> Value {
        keep::Keep::on(conn)
            .serve_get(KEY)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}))
    }

    pub fn keep(conn: &mut Connection, read: &Value) {
        let _ = keep::Keep::on(conn).serve_put(KEY, &read.to_string());
    }
}

/// Every row of the read, yours then the family's.
pub fn all(read: &Value) -> Vec<&Value> {
    prw_core::claimed::rows(read).collect()
}

pub fn done(row: &Value) -> bool {
    row["category"] == DONE
}

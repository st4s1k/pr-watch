//! The statuses Settings › Tickets › Jira moves picks from: each issue type's of the project of each ticket of the kept
//! read (`/rest/api/3/project/<KEY>/statuses`), kept a day in `pr-watch.db`, read again for a new site or project, or
//! when asked.
use prw_core::config::Settings;
use prw_core::jira::Jira;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{clock, keep};
use serde_json::{json, Value};

use crate::{columns, moves, read};

const KEY: &str = "tickets-statuses";

fn projects(read: &Value) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for row in read["rows"].as_array().into_iter().flatten() {
        if let Some(project) = row["key"]
            .as_str()
            .and_then(|key| key.rsplit_once('-'))
            .map(|(p, _)| p.to_string())
        {
            if !found.contains(&project) {
                found.push(project);
            }
        }
    }
    found
}

fn kept(conn: &Connection) -> Value {
    keep::serve_get(conn, KEY)
        .ok()
        .flatten()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| json!({}))
}

/// {"names", "ids": {status id: name}, "cats": {name: category key}, "projects", "at"}: as kept; read again when `fresh`, a day old, or another site's or projects'.
fn statuses(state_dir: &StateDir, conn: &mut Connection, fresh: bool, now: i64) -> Value {
    let site = Settings::of(state_dir)
        .setting("jira_site")
        .as_str()
        .unwrap_or("")
        .trim()
        .trim_end_matches('/')
        .to_string();
    let projects = projects(&read::kept(conn));
    let was = kept(conn);
    let same = was["site"] == site.as_str() && was["projects"] == json!(projects);
    let young = was["at"].as_i64().is_some_and(|at| now - at < clock::DAY)
        && was["ids"].is_object()
        && was["cats"].is_object();
    if same && !fresh && young {
        return was;
    }
    let nothing = json!({"names": [], "projects": projects, "at": 0});
    let Ok(jira) = Jira::open(state_dir) else {
        return if same { was } else { nothing };
    };
    if projects.is_empty() {
        return nothing;
    }
    let mut names: Vec<String> = Vec::new();
    let mut ids = serde_json::Map::new();
    let mut cats = serde_json::Map::new();
    for project in &projects {
        match jira.get(&format!("/rest/api/3/project/{project}/statuses")) {
            Ok(listed) => {
                for status in listed
                    .as_array()
                    .into_iter()
                    .flatten()
                    .flat_map(|kind| kind["statuses"].as_array().into_iter().flatten())
                {
                    let Some(name) = status["name"].as_str() else {
                        continue;
                    };
                    if let Some(id) = status["id"].as_str() {
                        ids.insert(id.to_string(), json!(name));
                    }
                    if let Some(key) = status["statusCategory"]["key"].as_str() {
                        cats.insert(name.to_string(), json!(key));
                    }
                    if !names.iter().any(|seen| seen == name) {
                        names.push(name.to_string());
                    }
                }
            }
            Err(fail) => {
                let mut left = if same { was } else { nothing };
                left["failed"] = json!(fail.to_string());
                return left;
            }
        }
    }
    let found = json!({"at": now, "site": site, "projects": projects, "names": names, "ids": ids, "cats": cats});
    let _ = keep::serve_put(conn, KEY, &found.to_string());
    found
}

/// {status id: name} of the kept statuses: how the board's columns, which list ids, are read.
pub(crate) fn names_by_id(
    state_dir: &StateDir,
    conn: &mut Connection,
    now: i64,
) -> serde_json::Map<String, Value> {
    statuses(state_dir, conn, false, now)["ids"]
        .as_object()
        .cloned()
        .unwrap_or_default()
}

/// {status name: category key} of the kept statuses; no call to Jira.
pub(crate) fn categories(conn: &Connection) -> serde_json::Map<String, Value> {
    kept(conn)["cats"].as_object().cloned().unwrap_or_default()
}

/// The part's answer: {"names", "projects", "at", "failed", "rows": {point: {"status": a name or "—", "how"}}}. "failed" is
/// why this read of Jira failed, or ""; the names are then the last read's, or none for a new site or project.
pub fn shown(state_dir: &StateDir, conn: &mut Connection, fresh: bool) -> Value {
    let found = statuses(state_dir, conn, fresh, clock::now());
    let rows: serde_json::Map<String, Value> = moves::rows(state_dir)
        .into_iter()
        .map(|(point, (status, how))| {
            (
                point.to_string(),
                json!({"status": status.unwrap_or_else(|| moves::NONE.to_string()), "how": how}),
            )
        })
        .collect();
    let at = found["at"]
        .as_i64()
        .filter(|at| *at > 0)
        .map_or(String::new(), clock::stamp);
    let names: Vec<String> = serde_json::from_value(found["names"].clone()).unwrap_or_default();
    json!({"names": columns::in_order(conn, names), "projects": found["projects"], "at": at,
        "failed": found["failed"].as_str().unwrap_or(""), "rows": rows})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_kept() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute("CREATE TABLE serve (name TEXT PRIMARY KEY, value TEXT)", [])
            .unwrap();
        let found = json!({"cats": {"Closed": "done"}, "ids": {}});
        keep::serve_put(&mut conn, KEY, &found.to_string()).unwrap();
        assert_eq!(categories(&conn)["Closed"], "done");
    }
}

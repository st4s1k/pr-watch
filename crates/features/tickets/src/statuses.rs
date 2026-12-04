use prw_core::config::Settings;
use prw_core::jirarest::JiraRest;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{clock, keep};
use serde_json::{json, Value};

use crate::columns::Columns;
use crate::moves::{self, Moves};
use crate::read::Read;

const KEY: &str = "tickets-statuses";

pub struct Statuses<'a> {
    pub state_dir: &'a StateDir,
    pub jira: Option<&'a dyn JiraRest>,
}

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

impl Statuses<'_> {
    fn kept(conn: &Connection) -> Value {
        keep::Keep::on(conn)
            .serve_get(KEY)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}))
    }

    fn statuses(&self, conn: &mut Connection, fresh: bool, now: i64) -> Value {
        let state_dir = self.state_dir;
        let site = Settings::of(state_dir)
            .setting("jira_site")
            .as_str()
            .unwrap_or("")
            .trim()
            .trim_end_matches('/')
            .to_string();
        let projects = projects(&Read::kept(conn));
        let was = Self::kept(conn);
        let same = was["site"] == site.as_str() && was["projects"] == json!(projects);
        let young = was["at"].as_i64().is_some_and(|at| now - at < clock::DAY)
            && was["ids"].is_object()
            && was["cats"].is_object();
        if same && !fresh && young {
            return was;
        }
        let nothing = json!({"names": [], "projects": projects, "at": 0});
        let Some(jira) = self.jira else {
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
        let _ = keep::Keep::on(conn).serve_put(KEY, &found.to_string());
        found
    }

    pub(crate) fn names_by_id(
        &self,
        conn: &mut Connection,
        now: i64,
    ) -> serde_json::Map<String, Value> {
        self.statuses(conn, false, now)["ids"]
            .as_object()
            .cloned()
            .unwrap_or_default()
    }

    pub(crate) fn categories(conn: &Connection) -> serde_json::Map<String, Value> {
        Self::kept(conn)["cats"]
            .as_object()
            .cloned()
            .unwrap_or_default()
    }

    pub fn kept_names(conn: &Connection) -> Vec<String> {
        let names: Vec<String> =
            serde_json::from_value(Self::kept(conn)["names"].clone()).unwrap_or_default();
        Columns::in_order(conn, names)
    }

    fn words(at: &str, projects: &[String], failed: &str) -> (String, String) {
        let line = if !at.is_empty() {
            format!(
                "Statuses read from Jira, project {}, at {at}.",
                projects.join(", ")
            )
        } else if projects.is_empty() && failed.is_empty() {
            "PR Watch knows no Jira project yet. The lists fill once My tickets shows a ticket of yours.".into()
        } else {
            "Statuses not read from Jira yet.".into()
        };
        let error = match (failed.is_empty(), at.is_empty()) {
            (true, _) => String::new(),
            (false, false) => {
                format!("The read from Jira failed: {failed}. The lists keep the last read.")
            }
            (false, true) => format!("The read from Jira failed: {failed}."),
        };
        (line, error)
    }

    pub fn shown(&self, conn: &mut Connection, fresh: bool) -> Value {
        let found = self.statuses(conn, fresh, clock::now());
        let rows: serde_json::Map<String, Value> = Moves {
            state_dir: self.state_dir,
        }
        .rows()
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
        let failed = found["failed"].as_str().unwrap_or("");
        let projects: Vec<String> =
            serde_json::from_value(found["projects"].clone()).unwrap_or_default();
        let on_this_mac = clock::parse(&at).map_or_else(|| at.clone(), clock::local_time);
        let (line, error) = Self::words(&on_this_mac, &projects, failed);
        json!({"names": Columns::in_order(conn, names), "projects": found["projects"], "at": at,
        "failed": failed, "line": line, "error": error, "rows": rows})
    }
}

#[cfg(test)]
#[path = "tests/statuses.rs"]
mod tests;

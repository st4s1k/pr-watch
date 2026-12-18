use prw_core::config::Settings;
use prw_core::log::OrLog;
use prw_core::ticketboard::TicketBoard;
use prw_sessions::lane::{Direct, Lane};
use prw_store::claimed::projects;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::columns::Columns;
use crate::moves::{self, Moves};
use crate::read::Read;

const KEY: &str = "tickets-statuses";

pub struct Statuses<'a> {
    pub state_dir: &'a StateDir,
    pub board: Option<&'a dyn TicketBoard>,
}

pub(crate) enum Plan {
    Kept(Value),
    Fetch(Fetch),
}

pub(crate) struct Fetch {
    site: String,
    projects: Vec<String>,
    was: Value,
    same: bool,
}

pub(crate) struct Found {
    value: Value,
    put: bool,
}

impl Statuses<'_> {
    fn kept(conn: &Db) -> Value {
        keep::Keep::on(conn)
            .serve_get(KEY)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}))
    }

    pub(crate) fn plan(&self, conn: &Db, fresh: bool, now: i64) -> Plan {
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
            return Plan::Kept(was);
        }
        let nothing = json!({"names": [], "projects": projects, "at": 0});
        if self.board.is_none() {
            return Plan::Kept(if same { was } else { nothing });
        }
        if projects.is_empty() {
            return Plan::Kept(nothing);
        }
        Plan::Fetch(Fetch {
            site,
            projects,
            was,
            same,
        })
    }

    pub(crate) fn fetch(board: &dyn TicketBoard, plan: Fetch, now: i64) -> Found {
        let Fetch {
            site,
            projects,
            was,
            same,
        } = plan;
        let mut names: Vec<String> = Vec::new();
        let mut ids = serde_json::Map::new();
        let mut cats = serde_json::Map::new();
        for project in &projects {
            match board.project_statuses(project) {
                Ok(listed) => {
                    for status in listed {
                        if status.name.is_empty() {
                            continue;
                        }
                        if !status.id.is_empty() {
                            ids.insert(status.id, json!(status.name));
                        }
                        if !status.category.is_empty() {
                            cats.insert(status.name.clone(), json!(status.category));
                        }
                        if !names.iter().any(|seen| seen == &status.name) {
                            names.push(status.name);
                        }
                    }
                }
                Err(fail) => {
                    let mut left = if same {
                        was
                    } else {
                        json!({"names": [], "projects": projects, "at": 0})
                    };
                    left["failed"] = json!(fail.to_string());
                    return Found {
                        value: left,
                        put: false,
                    };
                }
            }
        }
        Found {
            value: json!({"at": now, "site": site, "projects": projects, "names": names, "ids": ids, "cats": cats}),
            put: true,
        }
    }

    pub(crate) fn save(conn: &Db, found: &Value) {
        keep::Keep::on(conn)
            .serve_put(KEY, &found.to_string())
            .or_log("ticket statuses");
    }

    pub(crate) fn statuses_in(
        &self,
        lane: &impl Lane,
        fresh: bool,
        now: i64,
    ) -> Result<Value, prw_sessions::Error> {
        let fetch = match lane.read(|conn| self.plan(conn, fresh, now))? {
            Plan::Kept(value) => return Ok(value),
            Plan::Fetch(fetch) => fetch,
        };
        let Some(board) = self.board else {
            return Ok(fetch.was);
        };
        let found = Self::fetch(board, fetch, now);
        if found.put {
            let put = found.value.clone();
            lane.write(move |conn| Self::save(conn, &put))
                .or_log("ticket statuses");
        }
        Ok(found.value)
    }

    pub(crate) fn names_by_id_in(
        &self,
        lane: &impl Lane,
        now: i64,
    ) -> serde_json::Map<String, Value> {
        Self::ids_of(self.statuses_in(lane, false, now))
    }

    fn ids_of(found: Result<Value, prw_sessions::Error>) -> serde_json::Map<String, Value> {
        found
            .ok()
            .and_then(|found| found["ids"].as_object().cloned())
            .unwrap_or_default()
    }

    pub(crate) fn categories(conn: &Db) -> serde_json::Map<String, Value> {
        Self::kept(conn)["cats"]
            .as_object()
            .cloned()
            .unwrap_or_default()
    }

    pub fn kept_names(conn: &Db) -> Vec<String> {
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

    pub fn shown(&self, conn: &mut Db, fresh: bool) -> Value {
        self.shown_in(&Direct::on(conn), fresh)
            .unwrap_or_else(|why| json!({"ok": false, "message": why.to_string()}))
    }

    pub fn shown_in(&self, lane: &impl Lane, fresh: bool) -> Result<Value, prw_sessions::Error> {
        let found = self.statuses_in(lane, fresh, clock::now())?;
        lane.read(|conn| self.format(conn, &found))
    }

    fn format(&self, conn: &Db, found: &Value) -> Value {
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

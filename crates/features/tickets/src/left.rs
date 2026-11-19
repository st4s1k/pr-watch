//! `prw step <KEY> pr` asks Jira first: a ticket that is not yours any more, is Done, or is out of the active sprint
//! it was in at its start is no longer the session's to push (a ticket in a testing status stays yours, `testing.rs`).
//! The session is told to stop (exit 3) and nothing moves. A Jira that cannot be asked, or no login, lets it go on.

use prw_core::jira::Jira;
use prw_core::keep;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::Value;

use crate::read;
use crate::read::Ids;
use crate::testing::Testing;

const SPRINT: &str = "ticket-sprint";

/// The question of whether a session's ticket is still yours in Jira, asked in `state_dir`'s Jira.
pub struct Left<'a> {
    pub state_dir: &'a StateDir,
}

impl Left<'_> {
    /// Keeps the active sprint `row` is in at a start, the one the ticket must still be in before the push. A ticket
    /// in no active sprint keeps nothing.
    pub fn keep_sprint(conn: &mut Connection, row: &Value) {
        let key = row["key"].as_str().unwrap_or("");
        match row["sprint"]["name"].as_str() {
            Some(name) if row["sprint"]["state"] == "active" => {
                let _ = keep::Keep::on(conn).note_put(SPRINT, key, name);
            }
            _ => {
                let _ = keep::Keep::on(conn).note_del(SPRINT, key);
            }
        }
    }

    /// The line that stops the session when `key` left you in Jira, else none.
    pub fn stop(&self, conn: &Connection, key: &str) -> Option<String> {
        let key = prw_core::paths::ticket_of(key);
        let jira = Jira::open(self.state_dir).ok()?;
        let me = jira.get("/rest/api/3/myself").ok()?;
        let field = Ids::sprint_field(&jira);
        let wanted = ["assignee", "status"].map(String::from);
        let wanted = wanted
            .iter()
            .cloned()
            .chain(field.clone())
            .collect::<Vec<_>>();
        let issue = jira
            .get(&format!(
                "/rest/api/3/issue/{key}?fields={}",
                wanted.join(",")
            ))
            .ok()?;
        let fields = &issue["fields"];
        let tested =
            Testing::given(self.state_dir).named(fields["status"]["name"].as_str().unwrap_or(""));
        let kept = keep::Keep::on(conn).note_get(SPRINT, key).ok().flatten();
        let why = if fields["assignee"]["accountId"] != me["accountId"] && !tested {
            "it is not yours in Jira any more".to_string()
        } else if fields["status"]["statusCategory"]["key"] == "done" {
            "it is Done in Jira".to_string()
        } else {
            out_of(kept, fields, field.as_deref())?
        };
        Some(format!(
        "Stop: {key}: {why}. Push nothing; leave your branch, your folder and the plan as they are."
    ))
    }
}

/// "out of Sprint 42" when the ticket was in that active sprint at its start and is in no active one now.
fn out_of(kept: Option<String>, fields: &Value, field: Option<&str>) -> Option<String> {
    let name = kept?;
    let field = field?; // a site with no Sprint field has nothing to leave
    let sprints = fields[field].as_array().map_or(&[][..], Vec::as_slice);
    read::sprint(sprints)
        .is_none_or(|one| one["state"] != "active")
        .then(|| format!("it is out of {name} in Jira"))
}

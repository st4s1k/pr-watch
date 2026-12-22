use crate::Error;
use prw_core::sessions::Sessions;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::loads::{Load, Loads};
use serde_json::{json, Value};

use crate::record::Record;

pub struct View<'a> {
    sessions: &'a dyn Sessions,
    conn: &'a Db,
}

impl<'a> View<'a> {
    pub fn of(sessions: &'a dyn Sessions, conn: &'a Db) -> Self {
        Self { sessions, conn }
    }

    pub(crate) fn stamp(at: i64) -> Value {
        if at > 0 {
            json!(clock::stamp(at))
        } else {
            Value::Null
        }
    }

    pub fn record(record: &Record) -> Value {
        json!({
            "id": record.id, "kind": record.kind, "key": record.key, "pr": record.pr, "job": record.job,
            "claude": record.conversation.as_ref().map_or("", prw_types::ConversationId::as_str),
            "cli": record.cli.word(), "cliName": record.cli.name(),
            "cliWhy": record.cli_why, "continuedFrom": record.continued_from.as_ref().map_or("", prw_types::SessionId::as_str),
            "since": clock::stamp(record.since), "state": record.state,
            "folder": record.folder, "now": record.now, "tool": record.tool, "tool_at": Self::stamp(record.tool_at),
            "event": record.event, "event_at": Self::stamp(record.event_at),
            "doing": record.line.doing, "waits": record.line.waits, "on": record.line.on,
            "line_at": Self::stamp(record.line.at),
        })
    }

    fn merge(host: &mut Value, record: &Record) {
        let known = Self::record(record);
        if let Some(fields) = host.as_object_mut() {
            for name in [
                "kind",
                "key",
                "claude",
                "cli",
                "cliName",
                "cliWhy",
                "continuedFrom",
                "state",
                "folder",
                "now",
                "tool",
                "tool_at",
                "event",
                "event_at",
                "doing",
                "waits",
                "on",
                "line_at",
            ] {
                fields.insert(name.into(), known[name].clone());
            }
        }
    }

    pub fn live(&self) -> Result<Vec<Value>, Error> {
        let records = Record::live(self.conn)?;
        let mut hosts = self.sessions.list();
        for host in &mut hosts {
            if let Some(record) = records.iter().find(|record| {
                record
                    .host
                    .as_ref()
                    .is_some_and(|id| host["id"] == id.as_str())
            }) {
                Self::merge(host, record);
            }
        }
        Ok(hosts)
    }

    pub fn badge(&self) -> Result<Value, Error> {
        let sheet = self.sheet()?;
        let rogue = sheet.iter().filter(|one| one["rogue"] == true).count();
        let live = sheet
            .iter()
            .filter(|one| one["live"] == true && one["rogue"] != true)
            .count();
        Ok(json!({"live": live, "rogue": rogue}))
    }

    pub fn sheet(&self) -> Result<Vec<Value>, Error> {
        Loads::note(Load::SessionSheet);
        let hosts = self.sessions.list();
        let records = Record::all(self.conn)?;
        let mut sheet: Vec<Value> = records
            .iter()
            .map(|record| {
                let host = hosts.iter().find(|host| {
                    record
                        .host
                        .as_ref()
                        .is_some_and(|id| host["id"] == id.as_str())
                });
                let mut one = Self::record(record);
                one["live"] = json!(host.is_some() && record.state != "ended");
                one["attached"] = json!(host.is_some_and(|host| host["attached"] == true));
                one["rogue"] = json!(false);
                one
            })
            .collect();
        for host in hosts {
            let owned = records.iter().any(|record| {
                record.state != "ended"
                    && record
                        .host
                        .as_ref()
                        .is_some_and(|id| host["id"] == id.as_str())
            });
            if !owned {
                let mut one = host;
                one["live"] = json!(true);
                one["rogue"] = json!(true);
                one["state"] = json!("unknown");
                sheet.push(one);
            }
        }
        Ok(sheet)
    }
}

#[cfg(test)]
#[path = "tests/view.rs"]
pub(crate) mod tests;

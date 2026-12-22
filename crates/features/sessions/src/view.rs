use crate::Error;
use prw_core::sessions::Sessions;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::loads::{Load, Loads};
use serde_json::{json, Value};

use crate::hostsplit::HostSplit;
use crate::record::Record;
use crate::Standing;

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
        self.of_live(|records, split| {
            let live = records.iter().filter(|record| split.runs(record)).count();
            json!({"live": live, "rogue": split.rogues().len()})
        })
    }

    pub fn rogues(&self) -> Result<Vec<Value>, Error> {
        self.of_live(|_, split| Self::rogue_rows(split))
    }

    pub fn standing(&self, id: &str) -> Result<Standing, Error> {
        self.of_live(|records, split| {
            let ours = |record: &Record| record.id.as_str() == id && split.runs(record);
            if records.iter().any(ours) {
                Standing::Ours
            } else if split.rogues().iter().any(|host| host["id"] == id) {
                Standing::Rogue
            } else {
                Standing::NotRunning
            }
        })
    }

    fn of_live<T>(&self, answer: impl FnOnce(&[Record], &HostSplit) -> T) -> Result<T, Error> {
        let hosts = self.sessions.list();
        let records = Record::live(self.conn)?;
        Ok(answer(&records, &HostSplit::of(&hosts, &records)))
    }

    pub fn sheet(&self) -> Result<Vec<Value>, Error> {
        Loads::note(Load::SessionSheet);
        let hosts = self.sessions.list();
        let records = Record::all(self.conn)?;
        let split = HostSplit::of(&hosts, &records);
        let mut sheet: Vec<Value> = records
            .iter()
            .map(|record| {
                let mut one = Self::record(record);
                one["live"] = json!(split.runs(record));
                one["attached"] = json!(split
                    .host_of(record)
                    .is_some_and(|host| host["attached"] == true));
                one["rogue"] = json!(false);
                one
            })
            .collect();
        sheet.extend(Self::rogue_rows(&split));
        Ok(sheet)
    }

    fn rogue_rows(split: &HostSplit) -> Vec<Value> {
        split
            .rogues()
            .iter()
            .map(|host| {
                let mut one = (*host).clone();
                one["live"] = json!(true);
                one["rogue"] = json!(true);
                one["state"] = json!("unknown");
                one
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/view.rs"]
pub(crate) mod tests;

//! The sessions as people and the page read them: the live hosts with what their records say, and the Sessions sheet
//! (every session prw started, live or ended, and any host no record knows).
use crate::Error;
use prw_core::clock;
use prw_core::session::client::Client;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::record::Record;

/// The sessions as the page reads them, from one state folder and one db.
pub struct View<'a> {
    state_dir: &'a StateDir,
    conn: &'a Connection,
}

impl<'a> View<'a> {
    pub fn of(state_dir: &'a StateDir, conn: &'a Connection) -> Self {
        Self { state_dir, conn }
    }

    /// A time as the page reads it; null when there is none.
    pub(crate) fn stamp(at: i64) -> Value {
        if at > 0 {
            json!(clock::stamp(at))
        } else {
            Value::Null
        }
    }

    /// What a record says about its session.
    pub fn record(record: &Record) -> Value {
        json!({
            "id": record.id, "kind": record.kind, "key": record.key, "pr": record.pr, "job": record.job,
            "claude": record.claude, "since": clock::stamp(record.since), "state": record.state,
            "folder": record.folder, "now": record.now, "tool": record.tool, "tool_at": Self::stamp(record.tool_at),
            "event": record.event, "event_at": Self::stamp(record.event_at),
            "doing": record.line.doing, "waits": record.line.waits, "on": record.line.on,
            "line_at": Self::stamp(record.line.at),
        })
    }

    /// A host knows its id, what it was started for and whether a window is attached; its record adds the rest.
    fn merge(host: &mut Value, record: &Record) {
        let known = Self::record(record);
        if let Some(fields) = host.as_object_mut() {
            for name in [
                "kind", "key", "claude", "state", "folder", "now", "tool", "tool_at", "event",
                "event_at", "doing", "waits", "on", "line_at",
            ] {
                fields.insert(name.into(), known[name].clone());
            }
        }
    }

    /// The live hosts, each with the state and the live line of its record.
    pub fn live(&self) -> Result<Vec<Value>, Error> {
        let records = Record::live(self.conn)?;
        let mut hosts = Client::new(self.state_dir).list();
        for host in &mut hosts {
            if let Some(record) = records.iter().find(|record| host["id"] == record.host) {
                Self::merge(host, record);
            }
        }
        Ok(hosts)
    }

    /// The Sessions button's count: `{"live": the sessions prw holds now, "rogue": the hosts no record knows}`.
    pub fn badge(&self) -> Result<Value, Error> {
        let sheet = self.sheet()?;
        let rogue = sheet.iter().filter(|one| one["rogue"] == true).count();
        let live = sheet
            .iter()
            .filter(|one| one["live"] == true && one["rogue"] != true)
            .count();
        Ok(json!({"live": live, "rogue": rogue}))
    }

    /// Every session prw started, newest first, and the hosts no live record knows (rogue: nothing owns them).
    pub fn sheet(&self) -> Result<Vec<Value>, Error> {
        let hosts = Client::new(self.state_dir).list();
        let records = Record::all(self.conn)?;
        let mut sheet: Vec<Value> = records
            .iter()
            .map(|record| {
                let host = hosts.iter().find(|host| host["id"] == record.host);
                let mut one = Self::record(record);
                one["live"] = json!(host.is_some() && record.state != "ended");
                one["attached"] = json!(host.is_some_and(|host| host["attached"] == true));
                one["rogue"] = json!(false);
                one
            })
            .collect();
        for host in hosts {
            let owned = records
                .iter()
                .any(|record| record.state != "ended" && host["id"] == record.host);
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

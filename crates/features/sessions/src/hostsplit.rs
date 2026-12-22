use std::collections::{HashMap, HashSet};

use prw_types::SessionId;
use serde_json::Value;

use crate::record::Record;

pub(crate) struct HostSplit<'a> {
    running: HashMap<&'a str, &'a Value>,
    rogues: Vec<&'a Value>,
}

impl<'a> HostSplit<'a> {
    pub(crate) fn of(hosts: &'a [Value], records: &[Record]) -> Self {
        let owned: HashSet<&str> = records
            .iter()
            .filter(|record| record.state != "ended")
            .filter_map(|record| record.host.as_ref().map(SessionId::as_str))
            .collect();
        let id = |host: &'a Value| host["id"].as_str();
        Self {
            running: hosts
                .iter()
                .filter_map(|host| id(host).map(|id| (id, host)))
                .collect(),
            rogues: hosts
                .iter()
                .filter(|host| !id(host).is_some_and(|id| owned.contains(id)))
                .collect(),
        }
    }

    pub(crate) fn host_of(&self, record: &Record) -> Option<&'a Value> {
        self.running.get(record.host.as_ref()?.as_str()).copied()
    }

    pub(crate) fn runs(&self, record: &Record) -> bool {
        record.state != "ended" && self.host_of(record).is_some()
    }

    pub(crate) fn rogues(&self) -> &[&'a Value] {
        &self.rogues
    }
}

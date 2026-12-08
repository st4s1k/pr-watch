use prw_core::table::Who;
use prw_store::door::Call;
use serde_json::Value;

#[derive(Debug, PartialEq)]
pub struct Move {
    pub tbl: &'static str,
    pub key: String,
    pub event: &'static str,
    pub by: Who<'static>,
    pub why: String,
    pub job_kind: Option<&'static str>,
    pub read: i64,
}

impl Move {
    pub fn call<'a>(&'a self, by: &'a str) -> Call<'a> {
        Call {
            tbl: self.tbl,
            key: &self.key,
            event: self.event,
            by,
            version: None,
            why: Some(&self.why),
            job_kind: self.job_kind,
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Change {
    Move(Move),
    Note {
        kind: &'static str,
        key: String,
        value: Value,
    },
}

#[derive(Debug, PartialEq)]
pub enum Action {
    Say(String),
    Log(String),
    TellToFinish,
    RestartFix,
    BeginPlan,
}

#[derive(Debug, Default, PartialEq)]
pub struct Decision {
    pub changes: Vec<Change>,
    pub actions: Vec<Action>,
}

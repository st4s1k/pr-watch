use prw_core::table::Who;
use prw_store_call::Call;
use serde_json::Value;

use crate::door as prw_store_call;
use crate::keep::Staged;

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
            why: (!self.why.is_empty()).then_some(self.why.as_str()),
            job_kind: self.job_kind,
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Change {
    Move(Move),
    MoveSession(Move, String),
    Note {
        kind: &'static str,
        key: String,
        value: Value,
    },
    NoteText {
        kind: &'static str,
        key: String,
        value: String,
    },
    Clear {
        kind: &'static str,
        key: String,
    },
    PutItem {
        pr: String,
        item: String,
        kind: &'static str,
    },
    PutStaged {
        key: String,
        staged: Staged,
    },
}

#[derive(Debug, PartialEq)]
pub struct Decision<A> {
    pub changes: Vec<Change>,
    pub actions: Vec<A>,
}

impl<A> Default for Decision<A> {
    fn default() -> Self {
        Self {
            changes: Vec::new(),
            actions: Vec::new(),
        }
    }
}

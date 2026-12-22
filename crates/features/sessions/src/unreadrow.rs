use std::fmt;

use prw_store::store::{Row, SqlError, SqlResult};
use prw_usage::Pass;

use crate::Error;

#[derive(Debug)]
pub struct UnreadRow {
    pub id: String,
    pub pr: String,
    pub why: Error,
    pub pass: Option<Pass>,
}

impl UnreadRow {
    pub(crate) fn of(row: &Row, why: SqlError) -> Self {
        Self {
            id: row.get(0).unwrap_or_default(),
            pr: row.get(3).unwrap_or_default(),
            why: Error::Db(why),
            pass: Self::pass(row).ok(),
        }
    }

    fn pass(row: &Row) -> SqlResult<Pass> {
        let live = row.get::<_, String>(8)? != "ended";
        let event: String = row.get(11)?;
        let event_at = row.get(12)?;
        Ok(Pass {
            kind: row.get(1)?,
            claude: row.get(6)?,
            cli: row.get(23)?,
            folder: row.get(9)?,
            began: row.get(7)?,
            live,
            ended: (!live && event == "end").then_some(event_at),
        })
    }
}

impl fmt::Display for UnreadRow {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.pr.is_empty() {
            write!(out, "session {} could not be read: {}", self.id, self.why)
        } else {
            write!(
                out,
                "{}: its session {} could not be read: {}",
                self.pr, self.id, self.why
            )
        }
    }
}

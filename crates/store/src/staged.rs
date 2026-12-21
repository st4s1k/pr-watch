use rusqlite::types::Type;

use crate::store::{Row, SqlError, SqlResult};
use prw_types::commitsha::CommitSha;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Staged {
    pub folder: String,
    pub head: Option<CommitSha>,
    pub read: Option<CommitSha>,
}

impl Staged {
    pub(crate) fn of_row(row: &Row<'_>, from: usize) -> SqlResult<Staged> {
        let parse = |col: usize| -> SqlResult<Option<CommitSha>> {
            let text: String = row.get(col)?;
            if text.is_empty() {
                Ok(None)
            } else {
                text.parse().map(Some).map_err(|why| {
                    SqlError::FromSqlConversionFailure(col, Type::Text, Box::new(why))
                })
            }
        };
        let head = parse(from + 1)?;
        let read = parse(from + 2)?;
        Ok(Staged {
            folder: row.get(from)?,
            read: read.or_else(|| head.clone()),
            head,
        })
    }
}

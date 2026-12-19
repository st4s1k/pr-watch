use std::fmt;
use std::str::FromStr;

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, ValueRef};
use rusqlite::ToSql;
use serde::{Deserialize, Serialize};

#[repr(transparent)]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(try_from = "String")]
pub struct CommitSha(String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadCommitSha(String);

impl CommitSha {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_full(&self) -> bool {
        self.0.len() == 40
    }

    #[must_use]
    pub fn short(&self) -> CommitSha {
        CommitSha(self.0[..7].to_string())
    }

    fn valid(text: &str) -> bool {
        (7..=40).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_hexdigit())
    }
}

impl fmt::Display for CommitSha {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

impl Serialize for CommitSha {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl FromStr for CommitSha {
    type Err = BadCommitSha;

    fn from_str(text: &str) -> Result<CommitSha, BadCommitSha> {
        if Self::valid(text) {
            Ok(CommitSha(text.to_string()))
        } else {
            Err(BadCommitSha(text.to_string()))
        }
    }
}

impl TryFrom<String> for CommitSha {
    type Error = BadCommitSha;

    fn try_from(text: String) -> Result<CommitSha, BadCommitSha> {
        text.parse()
    }
}

impl ToSql for CommitSha {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::Borrowed(ValueRef::Text(self.0.as_bytes())))
    }
}

impl FromSql for CommitSha {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<CommitSha> {
        value
            .as_str()?
            .parse()
            .map_err(|err| FromSqlError::Other(Box::new(err)))
    }
}

impl fmt::Display for BadCommitSha {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{} is not a commit SHA", self.0)
    }
}

impl std::error::Error for BadCommitSha {}

#[cfg(test)]
#[path = "tests/commitsha.rs"]
mod tests;

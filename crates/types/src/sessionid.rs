use std::fmt;
use std::str::FromStr;

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, ValueRef};
use rusqlite::ToSql;
use serde::{Deserialize, Serialize};

#[repr(transparent)]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(try_from = "String")]
pub struct SessionId(String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadSessionId(String);

impl SessionId {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    #[must_use]
    pub fn suffixed(&self, round: u32) -> SessionId {
        SessionId(format!("{}-{round}", self.0))
    }

    pub(crate) fn valid(text: &str) -> bool {
        !text.is_empty()
            && !text.contains("..")
            && !text.contains(['/', '\\'])
            && !text.chars().any(|ch| ch.is_whitespace() || ch.is_control())
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

impl Serialize for SessionId {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl FromStr for SessionId {
    type Err = BadSessionId;

    fn from_str(text: &str) -> Result<SessionId, BadSessionId> {
        if Self::valid(text) {
            Ok(SessionId(text.to_string()))
        } else {
            Err(BadSessionId(text.to_string()))
        }
    }
}

impl TryFrom<String> for SessionId {
    type Error = BadSessionId;

    fn try_from(text: String) -> Result<SessionId, BadSessionId> {
        text.parse()
    }
}

impl ToSql for SessionId {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::Borrowed(ValueRef::Text(self.0.as_bytes())))
    }
}

impl FromSql for SessionId {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<SessionId> {
        value
            .as_str()?
            .parse()
            .map_err(|err| FromSqlError::Other(Box::new(err)))
    }
}

impl fmt::Display for BadSessionId {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{} is not a session id", self.0)
    }
}

impl std::error::Error for BadSessionId {}

#[cfg(test)]
#[path = "tests/sessionid.rs"]
mod tests;

use std::fmt;
use std::str::FromStr;

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, ValueRef};
use rusqlite::ToSql;
use serde::{Deserialize, Serialize};

#[repr(transparent)]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(try_from = "String")]
pub struct ConversationId(String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadConversationId(String);

impl ConversationId {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn from_known(text: String) -> ConversationId {
        ConversationId(text)
    }

    pub(crate) fn valid(text: &str) -> bool {
        !text.is_empty()
            && !text.contains("..")
            && !text.contains(['/', '\\'])
            && !text.chars().any(|ch| ch.is_whitespace() || ch.is_control())
    }
}

impl fmt::Display for ConversationId {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

impl Serialize for ConversationId {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl FromStr for ConversationId {
    type Err = BadConversationId;

    fn from_str(text: &str) -> Result<ConversationId, BadConversationId> {
        if Self::valid(text) {
            Ok(ConversationId(text.to_string()))
        } else {
            Err(BadConversationId(text.to_string()))
        }
    }
}

impl TryFrom<String> for ConversationId {
    type Error = BadConversationId;

    fn try_from(text: String) -> Result<ConversationId, BadConversationId> {
        text.parse()
    }
}

impl ToSql for ConversationId {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::Borrowed(ValueRef::Text(self.0.as_bytes())))
    }
}

impl FromSql for ConversationId {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<ConversationId> {
        value
            .as_str()?
            .parse()
            .map_err(|err| FromSqlError::Other(Box::new(err)))
    }
}

impl fmt::Display for BadConversationId {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{} is not a conversation id", self.0)
    }
}

impl std::error::Error for BadConversationId {}

#[cfg(test)]
#[path = "tests/conversationid.rs"]
mod tests;

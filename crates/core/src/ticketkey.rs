use std::fmt;
use std::str::FromStr;

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, ValueRef};
use rusqlite::ToSql;
use serde::{Deserialize, Serialize};

use crate::wire::{refused, Failure};

#[repr(transparent)]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(try_from = "String")]
pub struct TicketKey(String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadTicketKey(String);

impl TicketKey {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn valid(text: &str) -> bool {
        let Some((project, digits)) = text.split_once('-') else {
            return false;
        };
        let mut chars = project.bytes();
        let Some(first) = chars.next() else {
            return false;
        };
        first.is_ascii_uppercase()
            && chars.all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
            && !digits.is_empty()
            && digits.bytes().all(|b| b.is_ascii_digit())
    }

    pub fn parse_unit(text: &str) -> Result<(TicketKey, Option<&str>), BadTicketKey> {
        match text.split_once('@') {
            Some((key, repo))
                if !repo.is_empty()
                    && !repo.contains('@')
                    && !repo.chars().any(char::is_whitespace) =>
            {
                let key = key.parse().map_err(|_| BadTicketKey(text.to_string()))?;
                Ok((key, Some(repo)))
            }
            Some(_) => Err(BadTicketKey(text.to_string())),
            None => Ok((text.parse()?, None)),
        }
    }
}

impl fmt::Display for TicketKey {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

impl Serialize for TicketKey {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl FromStr for TicketKey {
    type Err = BadTicketKey;

    fn from_str(text: &str) -> Result<TicketKey, BadTicketKey> {
        if Self::valid(text) {
            Ok(TicketKey(text.to_string()))
        } else {
            Err(BadTicketKey(text.to_string()))
        }
    }
}

impl TryFrom<String> for TicketKey {
    type Error = BadTicketKey;

    fn try_from(text: String) -> Result<TicketKey, BadTicketKey> {
        text.parse()
    }
}

impl ToSql for TicketKey {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::Borrowed(ValueRef::Text(self.0.as_bytes())))
    }
}

impl FromSql for TicketKey {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<TicketKey> {
        value
            .as_str()?
            .parse()
            .map_err(|err| FromSqlError::Other(Box::new(err)))
    }
}

impl fmt::Display for BadTicketKey {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{} is not a ticket key (PROJECT-123)", self.0)
    }
}

impl std::error::Error for BadTicketKey {}

impl From<BadTicketKey> for Failure {
    fn from(bad: BadTicketKey) -> Failure {
        refused(bad.to_string())
    }
}

#[cfg(test)]
#[path = "tests/ticketkey.rs"]
mod tests;

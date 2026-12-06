use std::fmt;
use std::str::FromStr;

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, ValueRef};
use rusqlite::ToSql;
use serde::{Deserialize, Serialize};

#[repr(transparent)]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(try_from = "String")]
pub struct RepoName(String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadRepoName(String);

impl RepoName {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn from_known(text: String) -> RepoName {
        RepoName(text)
    }

    pub(crate) fn valid(text: &str) -> bool {
        !text.is_empty()
            && text != "."
            && !text.contains("..")
            && !text.chars().any(char::is_whitespace)
            && !text.contains(['/', '#', '@', '\\'])
    }
}

impl fmt::Display for RepoName {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

impl Serialize for RepoName {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl FromStr for RepoName {
    type Err = BadRepoName;

    fn from_str(text: &str) -> Result<RepoName, BadRepoName> {
        if Self::valid(text) {
            Ok(RepoName(text.to_string()))
        } else {
            Err(BadRepoName(text.to_string()))
        }
    }
}

impl TryFrom<String> for RepoName {
    type Error = BadRepoName;

    fn try_from(text: String) -> Result<RepoName, BadRepoName> {
        text.parse()
    }
}

impl ToSql for RepoName {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::Borrowed(ValueRef::Text(self.0.as_bytes())))
    }
}

impl FromSql for RepoName {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<RepoName> {
        value
            .as_str()?
            .parse()
            .map_err(|err| FromSqlError::Other(Box::new(err)))
    }
}

impl fmt::Display for BadRepoName {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{} is not a repo name", self.0)
    }
}

impl std::error::Error for BadRepoName {}

#[cfg(test)]
#[path = "tests/reponame.rs"]
mod tests;

use std::fmt;
use std::str::FromStr;

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, ValueRef};
use rusqlite::ToSql;
use serde::{Deserialize, Serialize};

use crate::reponame::RepoName;

#[repr(transparent)]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(try_from = "String")]
pub struct RepoSlug(String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadRepoSlug(String);

impl RepoSlug {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn owner(&self) -> &str {
        self.0.split_once('/').map_or("", |(owner, _)| owner)
    }

    pub fn name(&self) -> &str {
        self.0.split_once('/').map_or("", |(_, name)| name)
    }

    pub fn short_name(&self) -> RepoName {
        RepoName::from_known(self.name().to_string())
    }

    fn valid(text: &str) -> bool {
        let Some((owner, name)) = text.split_once('/') else {
            return false;
        };
        RepoName::valid(owner) && RepoName::valid(name)
    }
}

impl fmt::Display for RepoSlug {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

impl Serialize for RepoSlug {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl FromStr for RepoSlug {
    type Err = BadRepoSlug;

    fn from_str(text: &str) -> Result<RepoSlug, BadRepoSlug> {
        if Self::valid(text) {
            Ok(RepoSlug(text.to_string()))
        } else {
            Err(BadRepoSlug(text.to_string()))
        }
    }
}

impl TryFrom<String> for RepoSlug {
    type Error = BadRepoSlug;

    fn try_from(text: String) -> Result<RepoSlug, BadRepoSlug> {
        text.parse()
    }
}

impl ToSql for RepoSlug {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::Borrowed(ValueRef::Text(self.0.as_bytes())))
    }
}

impl FromSql for RepoSlug {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<RepoSlug> {
        value
            .as_str()?
            .parse()
            .map_err(|err| FromSqlError::Other(Box::new(err)))
    }
}

impl fmt::Display for BadRepoSlug {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{} is not a repo (owner/name)", self.0)
    }
}

impl std::error::Error for BadRepoSlug {}

#[cfg(test)]
#[path = "tests/reposlug.rs"]
mod tests;

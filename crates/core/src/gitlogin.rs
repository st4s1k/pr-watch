use std::fmt;
use std::str::FromStr;

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, ValueRef};
use rusqlite::ToSql;
use serde::{Deserialize, Serialize};

#[repr(transparent)]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(try_from = "String")]
pub struct GitLogin(String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadGitLogin(String);

impl GitLogin {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn eq_ignore_ascii_case(&self, other: &GitLogin) -> bool {
        self.0.eq_ignore_ascii_case(&other.0)
    }

    pub(crate) fn someone() -> GitLogin {
        GitLogin("someone".into())
    }

    pub(crate) fn valid(text: &str) -> bool {
        !text.is_empty()
            && !text.starts_with('.')
            && !text.ends_with('.')
            && !text.contains("..")
            && text
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '[' | ']'))
    }
}

impl fmt::Display for GitLogin {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

impl Serialize for GitLogin {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl FromStr for GitLogin {
    type Err = BadGitLogin;

    fn from_str(text: &str) -> Result<GitLogin, BadGitLogin> {
        if Self::valid(text) {
            Ok(GitLogin(text.to_string()))
        } else {
            Err(BadGitLogin(text.to_string()))
        }
    }
}

impl TryFrom<String> for GitLogin {
    type Error = BadGitLogin;

    fn try_from(text: String) -> Result<GitLogin, BadGitLogin> {
        text.parse()
    }
}

impl ToSql for GitLogin {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::Borrowed(ValueRef::Text(self.0.as_bytes())))
    }
}

impl FromSql for GitLogin {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<GitLogin> {
        value
            .as_str()?
            .parse()
            .map_err(|err| FromSqlError::Other(Box::new(err)))
    }
}

impl fmt::Display for BadGitLogin {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{} is not a git login", self.0)
    }
}

impl std::error::Error for BadGitLogin {}

#[cfg(test)]
#[path = "tests/gitlogin.rs"]
mod tests;

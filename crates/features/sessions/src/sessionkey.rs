use std::convert::Infallible;
use std::fmt;
use std::str::FromStr;

use prw_types::prkey::PrKey;
use prw_types::TicketKey;
use rusqlite::types::{FromSql, FromSqlResult, ToSqlOutput, Value, ValueRef};
use rusqlite::ToSql;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(from = "String")]
pub enum SessionKey {
    Ticket(TicketKey),
    Part(TicketKey, prw_types::reponame::RepoName),
    Pr(PrKey),
    Chat(String),
    #[default]
    Empty,
}

impl SessionKey {
    pub fn parse(text: &str) -> Self {
        if text.is_empty() {
            return Self::Empty;
        }
        if let Ok((ticket, repo)) = TicketKey::parse_unit(text) {
            return match repo {
                Some(repo) => Self::Part(ticket, repo),
                None => Self::Ticket(ticket),
            };
        }
        if let Ok(pr) = text.parse::<PrKey>() {
            return Self::Pr(pr);
        }
        Self::Chat(text.to_string())
    }

    pub fn part(ticket: TicketKey, repo: prw_types::reponame::RepoName) -> Self {
        Self::Part(ticket, repo)
    }

    pub fn ticket(&self) -> Option<&TicketKey> {
        match self {
            Self::Ticket(ticket) | Self::Part(ticket, _) => Some(ticket),
            Self::Pr(_) | Self::Chat(_) | Self::Empty => None,
        }
    }

    pub fn part_repo(&self) -> Option<&prw_types::reponame::RepoName> {
        match self {
            Self::Part(_, repo) => Some(repo),
            Self::Ticket(_) | Self::Pr(_) | Self::Chat(_) | Self::Empty => None,
        }
    }

    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }
}

impl fmt::Display for SessionKey {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ticket(ticket) => out.write_str(ticket.as_str()),
            Self::Part(ticket, repo) => write!(out, "{ticket}@{repo}"),
            Self::Pr(pr) => write!(out, "{pr}"),
            Self::Chat(id) => out.write_str(id),
            Self::Empty => Ok(()),
        }
    }
}

impl Serialize for SessionKey {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl FromStr for SessionKey {
    type Err = Infallible;

    fn from_str(text: &str) -> Result<Self, Infallible> {
        Ok(Self::parse(text))
    }
}

impl From<String> for SessionKey {
    fn from(text: String) -> Self {
        Self::parse(&text)
    }
}

impl ToSql for SessionKey {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::Owned(Value::Text(self.to_string())))
    }
}

impl FromSql for SessionKey {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        Ok(Self::parse(value.as_str()?))
    }
}

#[cfg(test)]
#[path = "tests/sessionkey.rs"]
mod tests;

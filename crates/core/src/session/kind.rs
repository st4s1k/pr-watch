//! The kinds of session. One closed set, so a kind is never compared as text: the word is only what a row stores and
//! what a person reads.

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    #[default]
    Review,
    Fix,
    Conflict,
    Check,
    Plan,
    Build,
    Chat,
    /// PR Watch's judge of one stuck session: it reads its watch log and asks for one move (`prw watch`).
    Watch,
    /// A session of yours on a PR or a ticket: no job of PR Watch's, no guard.
    Mine,
}

impl Kind {
    pub const ALL: [Kind; 9] = [
        Kind::Review,
        Kind::Fix,
        Kind::Conflict,
        Kind::Check,
        Kind::Plan,
        Kind::Build,
        Kind::Chat,
        Kind::Watch,
        Kind::Mine,
    ];

    /// The word a row stores and a person reads.
    pub fn word(self) -> &'static str {
        match self {
            Kind::Review => "review",
            Kind::Fix => "fix",
            Kind::Conflict => "conflict",
            Kind::Check => "check",
            Kind::Plan => "plan",
            Kind::Build => "build",
            Kind::Chat => "chat",
            Kind::Watch => "watch",
            Kind::Mine => "mine",
        }
    }

    /// None for a word that is no kind: the caller reports it (`prw-errors`).
    pub fn parse(word: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|kind| kind.word() == word)
    }

    /// Plan and build work on a ticket: they write its folder and read the skills the first prompt names.
    pub fn on_ticket(self) -> bool {
        matches!(self, Kind::Plan | Kind::Build)
    }
}

impl std::fmt::Display for Kind {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(self.word())
    }
}

/// A kind goes to a page as its word too.
impl serde::Serialize for Kind {
    fn serialize<S: serde::Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        out.serialize_str(self.word())
    }
}

/// A kind is stored as its word.
impl ToSql for Kind {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        self.word().to_sql()
    }
}

impl FromSql for Kind {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let word = value.as_str()?;
        Kind::parse(word)
            .ok_or_else(|| FromSqlError::Other(format!("{word} is no kind of session").into()))
    }
}

#[cfg(test)]
mod tests {
    use super::Kind;

    #[test]
    fn every_stored_kind_word_parses_back_to_the_same_kind() {
        for kind in Kind::ALL {
            assert_eq!(Kind::parse(kind.word()), Some(kind));
        }
        assert_eq!(Kind::parse("its"), None);
    }
}

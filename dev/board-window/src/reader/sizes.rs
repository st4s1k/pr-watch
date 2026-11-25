// An item's size and kind (the item files' `size` and `kind`), in the order a queue takes them: a size S, M, L or XL, a kind
// bug, parity, behaviour, feature, docs or polish. It was the lists in devboard/hooks/reader/item.ts and order.ts.
use serde::{Deserialize, Serialize};

/// An item's size; an XL takes an L's turn, after the L's
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Size {
    S,
    M,
    L,
    XL,
}

impl Size {
    /// The size as the item file and the board write it: "S"
    pub fn word(self) -> &'static str {
        match self {
            Size::S => "S",
            Size::M => "M",
            Size::L => "L",
            Size::XL => "XL",
        }
    }

    /// The turn slot an item of this size takes: S, M or L
    pub(crate) fn slot(self) -> usize {
        match self {
            Size::S => 0,
            Size::M => 1,
            Size::L | Size::XL => 2,
        }
    }
}

/// An item's kind, in the order a size takes them: bug, parity, behaviour, feature, docs, polish, then any other one word
/// (lowercase letters and hyphens, the maintainer 2026-11-04) as written, in the order of its letters
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(try_from = "String", into = "String")]
pub enum Kind {
    Bug,
    Parity,
    Behaviour,
    Feature,
    Docs,
    Polish,
    Other(String),
}

impl Kind {
    /// The kind as the item file and the board write it: "bug"
    pub fn word(&self) -> &str {
        match self {
            Kind::Bug => "bug",
            Kind::Parity => "parity",
            Kind::Behaviour => "behaviour",
            Kind::Feature => "feature",
            Kind::Docs => "docs",
            Kind::Polish => "polish",
            Kind::Other(word) => word,
        }
    }
}

impl TryFrom<String> for Kind {
    type Error = crate::Error;

    fn try_from(word: String) -> Result<Self, crate::Error> {
        let one_word = !word.is_empty()
            && word
                .split('-')
                .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase()));
        if !one_word {
            return Err(crate::Error::Unread(format!(
                "kind \"{word}\" is not one word of lowercase letters and hyphens"
            )));
        }
        Ok(match word.as_str() {
            "bug" => Kind::Bug,
            "parity" => Kind::Parity,
            "behaviour" => Kind::Behaviour,
            "feature" => Kind::Feature,
            "docs" => Kind::Docs,
            "polish" => Kind::Polish,
            _ => Kind::Other(word),
        })
    }
}

impl From<Kind> for String {
    fn from(kind: Kind) -> String {
        kind.word().to_string()
    }
}

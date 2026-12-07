use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Size {
    S,
    M,
    L,
    XL,
}

impl Size {
    pub fn word(self) -> &'static str {
        match self {
            Size::S => "S",
            Size::M => "M",
            Size::L => "L",
            Size::XL => "XL",
        }
    }

    pub fn of_word(word: &str) -> Option<Size> {
        match word {
            "S" => Some(Size::S),
            "M" => Some(Size::M),
            "L" => Some(Size::L),
            "XL" => Some(Size::XL),
            _ => None,
        }
    }

    pub(crate) fn slot(self) -> usize {
        match self {
            Size::S => 0,
            Size::M => 1,
            Size::L | Size::XL => 2,
        }
    }
}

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

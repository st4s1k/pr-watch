use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;

use crate::mineparts::Watch;
use crate::said::{Field, Said};
use crate::tickets::TicketsError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PrState {
    Open,
    Merged,
    Closed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Said")]
pub struct OwnerLine {
    pub kind: String,
    pub tone: String,
    pub label: String,
    pub text: String,
    pub href: String,
    pub title: String,
    pub state: Option<PrState>,
    pub said: Said,
}

impl OwnerLine {
    fn shape(&self) -> Said {
        self.said.shaped(vec![
            Field::shown("kind", &self.kind),
            Field::shown("tone", &self.tone),
            Field::shown("label", &self.label),
            Field::shown("text", &self.text),
            Field::shown("href", &self.href),
            Field::kept("title", &self.title),
            Field::kept("state", self.state),
        ])
    }

    pub fn word(&self, key: &str) -> Value {
        self.shape().get(key).cloned().unwrap_or_default()
    }
}

impl Serialize for OwnerLine {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.shape().serialize(serializer)
    }
}

impl TryFrom<Said> for OwnerLine {
    type Error = TicketsError;

    fn try_from(said: Said) -> Result<Self, TicketsError> {
        Ok(Self {
            kind: said.part("kind")?,
            tone: said.part("tone")?,
            label: said.part("label")?,
            text: said.part("text")?,
            href: said.part("href")?,
            title: said.part("title")?,
            state: said.part("state")?,
            said,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Said")]
pub struct TicketNote {
    pub text: String,
    pub reminded: String,
    pub yours: bool,
    pub parked: bool,
    pub href: String,
    pub said: Said,
}

impl TicketNote {
    pub fn word(&self, key: &str) -> &str {
        self.said
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
    }

    pub fn state(&self) -> &str {
        self.word("state")
    }
}

impl Serialize for TicketNote {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.said
            .shaped(vec![
                Field::shown("text", &self.text),
                Field::shown("reminded", &self.reminded),
                Field::shown("yours", self.yours),
                Field::shown("parked", self.parked),
                Field::shown("href", &self.href),
            ])
            .serialize(serializer)
    }
}

impl TryFrom<Said> for TicketNote {
    type Error = TicketsError;

    fn try_from(said: Said) -> Result<Self, TicketsError> {
        Ok(Self {
            text: said.part("text")?,
            reminded: said.part("reminded")?,
            yours: said.part("yours")?,
            parked: said.part("parked")?,
            href: said.part("href")?,
            said,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Said")]
pub struct RowButton {
    pub label: String,
    pub act: String,
    pub primary: Option<bool>,
    pub title: String,
    pub session: Option<Watch>,
    pub said: Said,
}

impl Serialize for RowButton {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.said
            .shaped(vec![
                Field::shown("label", &self.label),
                Field::shown("act", &self.act),
                Field::kept("primary", self.primary),
                Field::shown("title", &self.title),
                Field::kept("session", &self.session),
            ])
            .serialize(serializer)
    }
}

impl TryFrom<Said> for RowButton {
    type Error = TicketsError;

    fn try_from(said: Said) -> Result<Self, TicketsError> {
        Ok(Self {
            label: said.part("label")?,
            act: said.part("act")?,
            primary: said.part("primary")?,
            title: said.part("title")?,
            session: said.part("session")?,
            said,
        })
    }
}

#[cfg(test)]
#[path = "tests/ticketlines.rs"]
mod tests;

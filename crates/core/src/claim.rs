//! One claim on a ticket, read once from its `ticket-claim` note: who holds it and since when. The note is {by, who, at},
//! plus `own` (the reason) when a session handed the ticket back as your own task. Every reader of a claim goes
//! through this type, so no one reads the note's fields by hand.
use serde_json::{json, Value};

/// The name a claim by no one in particular carries.
const TERMINAL: &str = "a terminal";

/// Who holds a claim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Holder {
    /// A Claude session: its name, or the word "Start in my session" for the one PR Watch opens for you.
    Session(String),
    /// A tool such as the ticket board: its name.
    Tool(String),
    /// A terminal: no session is known.
    Terminal,
    /// An own task: `by` handed the ticket back to you, for `why`.
    Own { by: String, why: String },
}

impl Holder {
    /// Who holds it, as a name: "a terminal" for no one in particular.
    pub fn name(&self) -> &str {
        match self {
            Self::Session(name) | Self::Tool(name) | Self::Own { by: name, .. } => name,
            Self::Terminal => TERMINAL,
        }
    }
}

/// A claim on a ticket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    pub holder: Holder,
    /// When it was made, as the note keeps it.
    pub at: String,
}

impl Claim {
    /// The claim a note says. A note from before `who` is a session when it names one other than "a terminal".
    pub fn read(note: &Value) -> Self {
        let by = note["by"].as_str().unwrap_or("").to_string();
        let holder = match (note["own"].as_str(), note["who"].as_str()) {
            (Some(why), _) => Holder::Own {
                by: if by.is_empty() { TERMINAL.into() } else { by },
                why: why.to_string(),
            },
            (None, Some("session")) => Holder::Session(by),
            (None, Some("tool")) => Holder::Tool(by),
            (None, Some(_)) => Holder::Terminal,
            (None, None) if by.is_empty() || by == TERMINAL => Holder::Terminal,
            (None, None) => Holder::Session(by),
        };
        Self {
            holder,
            at: note["at"].as_str().unwrap_or("").to_string(),
        }
    }

    /// The note this claim is kept as.
    pub fn note(&self) -> Value {
        let who = match &self.holder {
            Holder::Session(_) | Holder::Own { .. } => "session",
            Holder::Tool(_) => "tool",
            Holder::Terminal => "terminal",
        };
        let mut note = json!({"by": self.name(), "who": who, "at": self.at});
        if let Holder::Own { why, .. } = &self.holder {
            note["own"] = json!(why);
        }
        note
    }

    /// Who holds it, as a name: "a terminal" for no one in particular.
    pub fn name(&self) -> &str {
        self.holder.name()
    }

    /// The reason of an own task; none for a plain claim.
    pub fn own(&self) -> Option<&str> {
        match &self.holder {
            Holder::Own { why, .. } => Some(why),
            Holder::Session(_) | Holder::Tool(_) | Holder::Terminal => None,
        }
    }
}

#[cfg(test)]
#[path = "tests/claim.rs"]
mod tests;

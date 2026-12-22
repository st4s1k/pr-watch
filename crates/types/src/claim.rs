use serde_json::{json, Value};

const TERMINAL: &str = "a terminal";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Holder {
    Session(String),
    Tool(String),
    Terminal,
    Own { by: String, why: String },
}

impl Holder {
    pub fn name(&self) -> &str {
        match self {
            Self::Session(name) | Self::Tool(name) | Self::Own { by: name, .. } => name,
            Self::Terminal => TERMINAL,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    pub holder: Holder,
    pub at: String,
}

impl Claim {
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

    pub fn name(&self) -> &str {
        self.holder.name()
    }

    pub fn session(&self) -> Option<&str> {
        match &self.holder {
            Holder::Session(name) => Some(name),
            Holder::Tool(_) | Holder::Terminal | Holder::Own { .. } => None,
        }
    }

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

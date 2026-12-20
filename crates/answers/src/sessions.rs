use std::collections::BTreeMap;
use std::path::PathBuf;

use prw_types::PrNumber;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::myprs::FoldPress;
use crate::wire::NullDefault;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionRow {
    pub id: String,
    pub name: String,
    pub facts: String,
    pub detail: String,
    pub tone: String,
    pub state: String,
    pub own: String,
    #[serde(rename = "startedAt")]
    pub started_at: Option<String>,
    #[serde(rename = "endedAt")]
    pub ended_at: Option<String>,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub watchlog: Vec<String>,
    pub repo: Option<String>,
    pub pr: Option<PrNumber>,
    pub key: String,
    pub presses: Vec<FoldPress>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl SessionRow {
    pub fn opens(&self) -> bool {
        self.own.is_empty()
    }

    pub fn ran(&self, now: i64) -> String {
        let at = |stamp: &Option<String>| stamp.as_deref().and_then(prw_types::clock::parse);
        let end = if self.state == "ended" {
            at(&self.ended_at)
        } else {
            Some(now)
        };
        match (at(&self.started_at), end) {
            (Some(start), Some(end)) => prw_types::clock::span(end - start),
            _ => String::new(),
        }
    }

    pub fn does(&self) -> &str {
        if self.opens() {
            &self.detail
        } else {
            ""
        }
    }

    pub fn under_name(&self) -> impl Iterator<Item = &str> {
        [self.facts.as_str(), self.does()]
            .into_iter()
            .chain(self.watchlog.iter().map(String::as_str))
            .filter(|line| !line.is_empty())
    }

    pub fn label(&self) -> String {
        [self.name.as_str(), &self.facts, self.does()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionsAnswer {
    pub rows: Vec<SessionRow>,
    pub page: usize,
    pub pages: usize,
    pub total: usize,
    pub live: usize,
    pub rogue: usize,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "String::is_empty"
    )]
    pub path: String,
}

impl SessionsAnswer {
    pub fn parse(body: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(body)
    }

    pub fn live_words(&self) -> String {
        format!(
            "{} live session{}",
            self.live,
            if self.live == 1 { "" } else { "s" }
        )
    }

    pub fn count_name(&self) -> String {
        match self.rogue {
            0 => format!("Sessions: {}", self.live_words()),
            rogue => format!("Sessions: {}, {rogue} rogue", self.live_words()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScreenHue {
    Text,
    Ground,
    Ansi(u8),
    Rgb(u8, u8, u8),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunStyle {
    pub italic: bool,
    pub under: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenRun {
    pub text: String,
    pub fg: ScreenHue,
    pub bg: ScreenHue,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub dim: bool,
    #[serde(flatten)]
    pub style: RunStyle,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Screen {
    #[serde(default)]
    pub ok: bool,
    pub live: bool,
    pub ended: String,
    pub rows: Vec<Vec<ScreenRun>>,
    pub history: usize,
    #[serde(default)]
    pub cursor: String,
    #[serde(default)]
    pub adds: bool,
    #[serde(default)]
    pub kept: usize,
}

impl Screen {
    pub fn parse(body: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(body)
    }

    pub fn follow(&mut self, old: Screen) -> usize {
        if !self.adds {
            return 0;
        }
        let mut rows = old.rows;
        rows.truncate(old.history);
        let above = rows.len() + self.history;
        let dropped = above.saturating_sub(self.kept);
        rows.append(&mut self.rows);
        rows.drain(..dropped);
        self.history = above - dropped;
        self.rows = rows;
        dropped
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenSize {
    pub cols: u16,
    pub rows: u16,
}

impl ScreenSize {
    pub fn parse_was(body: &str) -> Result<Self, serde_json::Error> {
        #[derive(Deserialize)]
        struct Sized {
            was: ScreenSize,
        }
        serde_json::from_str::<Sized>(body).map(|sized| sized.was)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExportTarget {
    pub session: String,
    pub repo: String,
    pub pr: Option<u64>,
    pub ticket: String,
    pub mine: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Exported {
    pub path: PathBuf,
    pub message: String,
}

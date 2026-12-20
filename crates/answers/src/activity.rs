use std::collections::BTreeMap;

use prw_types::PrNumber;
use serde::{Deserialize, Serialize, Serializer};

use crate::wire::{NullDefault, PercentEncode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivityKind {
    Guard,
    Review,
    Update,
    Config,
    Press,
    Learned,
}

impl ActivityKind {
    pub const ALL: [ActivityKind; 6] = [
        ActivityKind::Guard,
        ActivityKind::Review,
        ActivityKind::Update,
        ActivityKind::Config,
        ActivityKind::Press,
        ActivityKind::Learned,
    ];

    pub fn of(key: &str) -> Option<ActivityKind> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }

    pub fn key(self) -> &'static str {
        match self {
            ActivityKind::Guard => "guard",
            ActivityKind::Review => "review",
            ActivityKind::Update => "update",
            ActivityKind::Config => "config",
            ActivityKind::Press => "press",
            ActivityKind::Learned => "learned",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            ActivityKind::Guard => "Old Stale-main guard",
            ActivityKind::Review => "Review passes",
            ActivityKind::Update => "Updates",
            ActivityKind::Config => "Settings changed",
            ActivityKind::Press => "Your presses",
            ActivityKind::Learned => "Learned rules",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowGo<'a> {
    Open(&'a str),
    Settings,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ActivityRow {
    pub at: String,
    pub kind: String,
    pub repo: Option<String>,
    pub number: Option<PrNumber>,
    pub text: String,
    pub detail: String,
    pub url: Option<String>,
    pub rev_id: Option<String>,
    pub undone: bool,
    pub repeat: bool,
    pub promote_id: Option<String>,
}

#[derive(Serialize)]
struct BaseRowWire<'a> {
    at: &'a str,
    kind: &'a str,
    repo: &'a Option<String>,
    number: &'a Option<PrNumber>,
    text: &'a str,
    detail: &'a str,
    url: &'a Option<String>,
}

#[derive(Serialize)]
struct LearnedRowWire<'a> {
    at: &'a str,
    kind: &'a str,
    repo: &'a Option<String>,
    number: &'a Option<PrNumber>,
    text: &'a str,
    detail: &'a str,
    url: &'a Option<String>,
    rev_id: &'a Option<String>,
    undone: bool,
    repeat: bool,
    promote_id: &'a Option<String>,
}

impl Serialize for ActivityRow {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.kind == "learned" {
            LearnedRowWire {
                at: &self.at,
                kind: &self.kind,
                repo: &self.repo,
                number: &self.number,
                text: &self.text,
                detail: &self.detail,
                url: &self.url,
                rev_id: &self.rev_id,
                undone: self.undone,
                repeat: self.repeat,
                promote_id: &self.promote_id,
            }
            .serialize(serializer)
        } else {
            BaseRowWire {
                at: &self.at,
                kind: &self.kind,
                repo: &self.repo,
                number: &self.number,
                text: &self.text,
                detail: &self.detail,
                url: &self.url,
            }
            .serialize(serializer)
        }
    }
}

impl ActivityRow {
    pub fn kind(&self) -> Option<ActivityKind> {
        ActivityKind::of(&self.kind)
    }

    pub fn go(&self) -> Option<RowGo<'_>> {
        match (
            self.url.as_deref().filter(|url| !url.is_empty()),
            self.kind(),
        ) {
            (Some(url), _) => Some(RowGo::Open(url)),
            (None, Some(ActivityKind::Config)) => Some(RowGo::Settings),
            (None, _) => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelLine {
    pub cli: String,
    pub kind: String,
    pub label: String,
    pub model: String,
    pub passes: usize,
    pub found: Option<usize>,
    pub missed: Option<usize>,
    pub units: Option<i64>,
    pub share: Option<i64>,
    pub facts: String,
    pub cells: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ActivityAnswer {
    pub items: Vec<ActivityRow>,
    pub page: usize,
    pub pages: usize,
    pub total: usize,
    pub kinds: BTreeMap<String, usize>,
    pub repos: Vec<String>,
    pub models: Vec<ModelLine>,
    #[serde(rename = "hasClaude", default = "NullDefault::default_true")]
    pub has_claude: bool,
    pub path: String,
}

impl Default for ActivityAnswer {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            page: 0,
            pages: 0,
            total: 0,
            kinds: BTreeMap::new(),
            repos: Vec::new(),
            models: Vec::new(),
            has_claude: true,
            path: String::new(),
        }
    }
}

impl ActivityAnswer {
    pub fn parse(body: &str) -> Result<ActivityAnswer, serde_json::Error> {
        serde_json::from_str(body)
    }

    pub fn count(&self, kind: ActivityKind) -> usize {
        self.kinds.get(kind.key()).copied().unwrap_or(0)
    }

    pub fn all(&self) -> usize {
        self.kinds.values().sum()
    }

    pub fn listed(&self, picked: Option<ActivityKind>) -> Vec<ActivityKind> {
        ActivityKind::ALL
            .into_iter()
            .filter(|kind| {
                !matches!(*kind, ActivityKind::Guard | ActivityKind::Learned)
                    || self.count(*kind) > 0
                    || picked == Some(*kind)
            })
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivityAsk {
    pub kind: Option<ActivityKind>,
    pub repo: Option<String>,
    pub page: usize,
}

impl Default for ActivityAsk {
    fn default() -> Self {
        ActivityAsk {
            kind: None,
            repo: None,
            page: 1,
        }
    }
}

impl ActivityAsk {
    pub fn query(&self) -> String {
        let mut parts = Vec::new();
        if let Some(kind) = self.kind {
            parts.push(format!("kind={}", kind.key()));
        }
        if let Some(repo) = &self.repo {
            parts.push(format!("repo={}", PercentEncode::encode(repo)));
        }
        parts.push(format!("page={}", self.page));
        parts.join("&")
    }
}

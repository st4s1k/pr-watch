use serde::{Deserialize, Serialize};

use crate::wire::{NullDefault, PercentEncode};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RecentKind {
    New,
    Push,
    Reply,
    Resolved,
    Main,
    Released,
    Failed,
    Recovered,
    Update,
    #[default]
    Other,
}

impl RecentKind {
    pub fn of(word: &str) -> RecentKind {
        match word {
            "new" => RecentKind::New,
            "push" => RecentKind::Push,
            "reply" => RecentKind::Reply,
            "resolved" => RecentKind::Resolved,
            "main" => RecentKind::Main,
            "released" => RecentKind::Released,
            "failed" => RecentKind::Failed,
            "recovered" => RecentKind::Recovered,
            "update" => RecentKind::Update,
            _ => RecentKind::Other,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Doer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub login: String,
    pub name: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub said: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecentItem {
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub kind: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub what: String,
    pub full: Option<String>,
    pub url: Option<String>,
    pub author: Option<Doer>,
}

impl RecentItem {
    pub fn kind(&self) -> RecentKind {
        RecentKind::of(&self.kind)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecentAnswer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub items: Vec<RecentItem>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub page: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub pages: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub total: usize,
}

impl RecentAnswer {
    pub fn parse(body: &str) -> Result<RecentAnswer, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentAsk {
    pub repo: Option<String>,
    pub page: usize,
}

impl Default for RecentAsk {
    fn default() -> Self {
        RecentAsk {
            repo: None,
            page: 1,
        }
    }
}

impl RecentAsk {
    pub fn query(&self) -> String {
        let mut parts = Vec::new();
        if let Some(repo) = &self.repo {
            parts.push(format!("repo={}", PercentEncode::encode(repo)));
        }
        parts.push(format!("page={}", self.page));
        parts.join("&")
    }
}

use crate::myprs::null_default;
use crate::prw::Prw;
use crate::query::Query;
use prw_ui::icons::Icon;
use prw_ui::theme::Tone;
use serde::Deserialize;
use std::sync::mpsc::{Receiver, TryRecvError};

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

    pub fn icon(self) -> Icon {
        match self {
            RecentKind::New => Icon::Plus,
            RecentKind::Push => Icon::Commit,
            RecentKind::Reply => Icon::Comment,
            RecentKind::Resolved | RecentKind::Recovered => Icon::Check,
            RecentKind::Main => Icon::PullRequest,
            RecentKind::Released => Icon::Unlock,
            RecentKind::Failed => Icon::Warning,
            RecentKind::Update => Icon::Download,
            RecentKind::Other => Icon::Activity,
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            RecentKind::New
            | RecentKind::Push
            | RecentKind::Reply
            | RecentKind::Resolved
            | RecentKind::Main => Tone::Blue,
            RecentKind::Released | RecentKind::Recovered | RecentKind::Update => Tone::Green,
            RecentKind::Failed => Tone::Red,
            RecentKind::Other => Tone::Muted,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Doer {
    #[serde(deserialize_with = "null_default")]
    pub login: String,
    pub name: Option<String>,
    #[serde(deserialize_with = "null_default")]
    pub said: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RecentItem {
    #[serde(deserialize_with = "null_default")]
    pub at: String,
    #[serde(deserialize_with = "null_default")]
    pub kind: String,
    #[serde(deserialize_with = "null_default")]
    pub what: String,
    pub full: Option<String>,
    pub url: Option<String>,
    pub author: Option<Doer>,
}

impl RecentItem {
    pub fn kind(&self) -> RecentKind {
        RecentKind::of(&self.kind)
    }

    pub fn when(&self, now: i64) -> String {
        let when = crate::logrow::LogRow::when_ago(&self.at, now);
        match self.author.as_ref().filter(|doer| !doer.said) {
            Some(doer) => format!(
                "{when} \u{b7} by {}",
                doer.name.as_deref().unwrap_or(&doer.login)
            ),
            None => when,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RecentAnswer {
    #[serde(deserialize_with = "null_default")]
    pub items: Vec<RecentItem>,
    #[serde(deserialize_with = "null_default")]
    pub page: usize,
    #[serde(deserialize_with = "null_default")]
    pub pages: usize,
    #[serde(deserialize_with = "null_default")]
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
            parts.push(format!("repo={}", Query::encoded(repo)));
        }
        parts.push(format!("page={}", self.page));
        parts.join("&")
    }
}

type Reading = Receiver<Result<RecentAnswer, String>>;

#[derive(Default)]
pub struct RecentState {
    pub answer: Option<RecentAnswer>,
    pub failed: Option<String>,
    pub ask: RecentAsk,
    reading: Option<Reading>,
    again: bool,
    was_shown: bool,
}

impl RecentState {
    pub fn read(&mut self, prw: &dyn Prw) {
        if self.reading.is_some() {
            self.again = true;
        } else {
            self.reading = Some(prw.recent(self.ask.clone()));
        }
    }

    pub fn opened(&mut self, prw: &dyn Prw, shown: bool, repo: Option<&str>) {
        if self.ask.repo.as_deref() != repo {
            self.ask.repo = repo.map(str::to_string);
            self.ask.page = 1;
            if shown {
                self.read(prw);
            }
        } else if shown && !self.was_shown {
            self.read(prw);
        }
        self.was_shown = shown;
    }

    pub fn page(&mut self, prw: &dyn Prw, page: usize) {
        self.ask.page = page.max(1);
        self.again = false;
        self.reading = Some(prw.recent(self.ask.clone()));
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        if let Some(receiver) = &self.reading {
            let result = match receiver.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    Err("Reading Recent ended without an answer".into())
                }
            };
            self.reading = None;
            match result {
                Ok(answer) => {
                    self.failed = None;
                    if !self.again {
                        self.ask.page = answer.page.max(1);
                    }
                    self.answer = Some(answer);
                }
                Err(why) => self.failed = Some(why),
            }
        }
        if self.again && self.reading.is_none() {
            self.again = false;
            self.reading = Some(prw.recent(self.ask.clone()));
        }
    }
}

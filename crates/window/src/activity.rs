use crate::prw::Prw;
use crate::query::Query;
use prw_types::PrNumber;
use prw_ui::icons::Icon;
use prw_ui::theme::Tone;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivityKind {
    Guard,
    Review,
    Update,
    Config,
    Press,
}

impl ActivityKind {
    pub const ALL: [ActivityKind; 5] = [
        ActivityKind::Guard,
        ActivityKind::Review,
        ActivityKind::Update,
        ActivityKind::Config,
        ActivityKind::Press,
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
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            ActivityKind::Guard => "Old Stale-main guard",
            ActivityKind::Review => "Review passes",
            ActivityKind::Update => "Updates",
            ActivityKind::Config => "Settings changed",
            ActivityKind::Press => "Your presses",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            ActivityKind::Guard => Icon::Cross,
            ActivityKind::Review => Icon::PullRequest,
            ActivityKind::Update => Icon::Refresh,
            ActivityKind::Config => Icon::Gear,
            ActivityKind::Press => Icon::Check,
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            ActivityKind::Guard => Tone::Muted,
            ActivityKind::Review => Tone::Blue,
            ActivityKind::Update => Tone::Green,
            ActivityKind::Config | ActivityKind::Press => Tone::Plain,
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ModelLine {
    pub label: String,
    pub model: String,
    pub facts: String,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ActivityAnswer {
    pub items: Vec<ActivityRow>,
    pub page: usize,
    pub pages: usize,
    pub total: usize,
    pub kinds: BTreeMap<String, usize>,
    pub repos: Vec<String>,
    pub models: Vec<ModelLine>,
    #[serde(rename = "hasClaude", default = "default_true")]
    pub has_claude: bool,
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
                *kind != ActivityKind::Guard || self.count(*kind) > 0 || picked == Some(*kind)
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
            parts.push(format!("repo={}", Query::encoded(repo)));
        }
        parts.push(format!("page={}", self.page));
        parts.join("&")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActivityGo {
    Read,
    Kind(Option<ActivityKind>),
    Repo(Option<String>),
    Page(usize),
    Open(String),
    Settings,
}

type Reading = Receiver<Result<ActivityAnswer, String>>;

pub struct ActivityState {
    pub answer: Option<ActivityAnswer>,
    pub failed: Option<String>,
    pub ask: ActivityAsk,
    pub models_open: bool,
    reading: Option<Reading>,
    again: bool,
    was_shown: bool,
}

impl Default for ActivityState {
    fn default() -> Self {
        ActivityState {
            answer: None,
            failed: None,
            ask: ActivityAsk::default(),
            models_open: true,
            reading: None,
            again: false,
            was_shown: false,
        }
    }
}

impl ActivityState {
    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    pub fn read(&mut self, prw: &dyn Prw) {
        if self.reading.is_some() {
            self.again = true;
        } else {
            self.reading = Some(prw.activity(self.ask.clone()));
        }
    }

    pub fn opened(&mut self, prw: &dyn Prw, shown: bool) {
        if shown && !self.was_shown {
            self.read(prw);
        }
        self.was_shown = shown;
    }

    pub fn pick_kind(&mut self, prw: &dyn Prw, kind: Option<ActivityKind>) {
        self.ask.kind = kind;
        self.ask.page = 1;
        self.read(prw);
    }

    pub fn pick_repo(&mut self, prw: &dyn Prw, repo: Option<String>) {
        self.ask.repo = repo;
        self.ask.page = 1;
        self.read(prw);
    }

    pub fn page(&mut self, prw: &dyn Prw, page: usize) {
        self.ask.page = page.max(1);
        self.read(prw);
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        if let Some(receiver) = &self.reading {
            let result = match receiver.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    Err("Reading Activity ended without an answer".into())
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
            self.reading = Some(prw.activity(self.ask.clone()));
        }
    }
}

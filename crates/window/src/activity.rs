use crate::prw::Prw;
use crate::query::Query;
use crate::reading::Reading;
use crate::toolfeed::Presses;
use prw_types::PrNumber;
use prw_ui::icons::Icon;
use prw_ui::theme::Tone;
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeMap;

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

    pub fn icon(self) -> Icon {
        match self {
            ActivityKind::Guard => Icon::Cross,
            ActivityKind::Review => Icon::PullRequest,
            ActivityKind::Update => Icon::Refresh,
            ActivityKind::Config => Icon::Gear,
            ActivityKind::Press => Icon::Check,
            ActivityKind::Learned => Icon::Activity,
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            ActivityKind::Guard => Tone::Muted,
            ActivityKind::Review | ActivityKind::Learned => Tone::Blue,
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
    pub rev_id: Option<String>,
    pub undone: bool,
    pub repeat: bool,
    pub promote_id: Option<String>,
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
    UndoLearned(String),
    PromoteLearned { rev_id: String, accept: bool },
}

pub struct ActivityState {
    pub ask: ActivityAsk,
    pub models_open: bool,
    pub(crate) reading: Reading<ActivityAnswer>,
    presses: Presses,
    was_shown: bool,
}

impl Default for ActivityState {
    fn default() -> Self {
        ActivityState {
            ask: ActivityAsk::default(),
            models_open: true,
            reading: Reading::new("Reading Activity"),
            presses: Presses::default(),
            was_shown: false,
        }
    }
}

impl ActivityState {
    pub fn answer(&self) -> Option<&ActivityAnswer> {
        self.reading.answer()
    }

    pub fn failed(&self) -> Option<&str> {
        self.reading.failed()
    }

    pub fn is_reading(&self) -> bool {
        self.reading.is_reading()
    }

    pub fn undo_learned(&mut self, rev_id: &str, prw: &dyn Prw) {
        let body = json!({"rev_id": rev_id});
        self.presses.send("learned", || {
            prw.tool_post("/api/activity/learned/undo".into(), body)
        });
    }

    pub fn promote_learned(&mut self, rev_id: &str, accept: bool, prw: &dyn Prw) {
        let body = json!({"rev_id": rev_id, "accept": accept});
        self.presses.send("learned", || {
            prw.tool_post("/api/activity/learned/promote".into(), body)
        });
    }

    pub fn read(&mut self, prw: &dyn Prw) {
        self.reading.ask(|| prw.activity(self.ask.clone()));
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
        let again = self.reading.has_again();
        if let Some(answer) = self.reading.poll_once() {
            if !again {
                self.ask.page = answer.page.max(1);
            }
        } else if self.reading.is_reading() {
            return;
        }
        for (_, told) in self.presses.poll() {
            if told.ok {
                self.reading.set_failed(None);
                self.read(prw);
            } else {
                self.reading.set_failed(Some(told.message()));
            }
        }
        self.reading
            .retry_if_again(|| prw.activity(self.ask.clone()));
    }

    pub fn poll_pane(&mut self, prw: &dyn Prw, shown: bool) {
        self.opened(prw, shown);
        self.poll(prw);
    }

    pub fn go(&mut self, go: ActivityGo, prw: &dyn Prw) -> Option<ActivityOut> {
        match go {
            ActivityGo::Read => self.read(prw),
            ActivityGo::Kind(kind) => self.pick_kind(prw, kind),
            ActivityGo::Repo(repo) => self.pick_repo(prw, repo),
            ActivityGo::Page(page) => self.page(prw, page),
            ActivityGo::Open(url) => return Some(ActivityOut::Open(url)),
            ActivityGo::Settings => return Some(ActivityOut::Settings),
            ActivityGo::UndoLearned(rev_id) => self.undo_learned(&rev_id, prw),
            ActivityGo::PromoteLearned { rev_id, accept } => {
                self.promote_learned(&rev_id, accept, prw);
            }
        }
        None
    }
}

pub enum ActivityOut {
    Open(String),
    Settings,
}

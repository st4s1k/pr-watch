// The Activity tab's data: the wire types of `GET /api/activity` (what PR Watch did under your name, newest first, a page at
// a time, filtered by `prw`) and the state that asks for it. The window works nothing out: the count of each kind, the
// pages and the words of "Models this week" are what `prw` gave.
use crate::prw::Prw;
use prw_ui::icons::Icon;
use prw_ui::theme::Tone;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError};

/// The kinds of row Activity filters by, in the order `prw` lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivityKind {
    Guard,
    Review,
    Update,
    Config,
}

impl ActivityKind {
    pub const ALL: [ActivityKind; 4] = [
        ActivityKind::Guard,
        ActivityKind::Review,
        ActivityKind::Update,
        ActivityKind::Config,
    ];

    /// The kind a word of `prw` names; none for a word this window does not know.
    pub fn of(key: &str) -> Option<ActivityKind> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }

    /// The word `prw` keeps it under.
    pub fn key(self) -> &'static str {
        match self {
            ActivityKind::Guard => "guard",
            ActivityKind::Review => "review",
            ActivityKind::Update => "update",
            ActivityKind::Config => "config",
        }
    }

    /// Its name in the Kind filter.
    pub fn word(self) -> &'static str {
        match self {
            ActivityKind::Guard => "Old Stale-main guard",
            ActivityKind::Review => "Review passes",
            ActivityKind::Update => "Updates",
            ActivityKind::Config => "Settings changed",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            ActivityKind::Guard => Icon::Cross,
            ActivityKind::Review => Icon::PullRequest,
            ActivityKind::Update => Icon::Refresh,
            ActivityKind::Config => Icon::Gear,
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            ActivityKind::Guard => Tone::Muted,
            ActivityKind::Review => Tone::Blue,
            ActivityKind::Update => Tone::Green,
            ActivityKind::Config => Tone::Plain,
        }
    }
}

/// Where a click on a row goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowGo {
    /// The row's page, such as its PR on GitHub.
    Open(String),
    /// A settings change shows Settings.
    Settings,
}

/// One row: when it happened (the log's own stamp), its kind, the PR it is about, what it says in short, the log's own
/// line, and the page it opens.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ActivityRow {
    pub at: String,
    pub kind: String,
    pub repo: Option<String>,
    pub number: Option<u64>,
    pub text: String,
    pub detail: String,
    pub url: Option<String>,
}

impl ActivityRow {
    pub fn kind(&self) -> Option<ActivityKind> {
        ActivityKind::of(&self.kind)
    }

    /// Where a click goes: its page when it has one, else Settings for a settings change. An update opens nothing until
    /// What's new has moved to the window.
    pub fn go(&self) -> Option<RowGo> {
        match (
            self.url.as_deref().filter(|url| !url.is_empty()),
            self.kind(),
        ) {
            (Some(url), _) => Some(RowGo::Open(url.to_string())),
            (None, Some(ActivityKind::Config)) => Some(RowGo::Settings),
            (None, _) => None,
        }
    }
}

/// One line of "Models this week": a kind of session and the model it ran with, and the facts of its week as `prw` words
/// them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ModelLine {
    pub label: String,
    pub model: String,
    pub facts: String,
}

/// The whole `GET /api/activity` answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ActivityAnswer {
    /// The rows of this page.
    pub items: Vec<ActivityRow>,
    pub page: usize,
    pub pages: usize,
    /// How many rows the filters let through.
    pub total: usize,
    /// How many rows each kind has in all, whatever the filters.
    pub kinds: BTreeMap<String, usize>,
    /// Each repo that has a row, once.
    pub repos: Vec<String>,
    /// The folder `prw` keeps the logs in.
    pub path: String,
    pub models: Vec<ModelLine>,
}

impl ActivityAnswer {
    pub fn parse(body: &str) -> Result<ActivityAnswer, serde_json::Error> {
        serde_json::from_str(body)
    }

    /// How many rows a kind has in all.
    pub fn count(&self, kind: ActivityKind) -> usize {
        self.kinds.get(kind.key()).copied().unwrap_or(0)
    }

    /// How many rows the log has in all: the filters aside.
    pub fn all(&self) -> usize {
        self.kinds.values().sum()
    }

    /// The kinds the Kind filter lists: the old guard's only while it has rows or is the one picked.
    pub fn listed(&self, picked: Option<ActivityKind>) -> Vec<ActivityKind> {
        ActivityKind::ALL
            .into_iter()
            .filter(|kind| {
                *kind != ActivityKind::Guard || self.count(*kind) > 0 || picked == Some(*kind)
            })
            .collect()
    }
}

/// What Activity is asked for: a kind and a repo to show (None for all), and the page, counted from 1.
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
    /// The address's query: the kind and the repo when they are set, and the page.
    pub fn query(&self) -> String {
        let mut parts = Vec::new();
        if let Some(kind) = self.kind {
            parts.push(format!("kind={}", kind.key()));
        }
        if let Some(repo) = &self.repo {
            parts.push(format!("repo={}", Self::encoded(repo)));
        }
        parts.push(format!("page={}", self.page));
        parts.join("&")
    }

    /// A query value with everything but letters, digits and `-._~` as `%XX`, so a repo's `/` and a stray `&` stay in it.
    fn encoded(value: &str) -> String {
        value
            .bytes()
            .map(|byte| match byte {
                b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' | b'-' | b'.' | b'_' | b'~' => {
                    (byte as char).to_string()
                }
                other => format!("%{other:02X}"),
            })
            .collect()
    }
}

/// What the Activity tab asks of the window in a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActivityGo {
    /// The refresh icon: read again.
    Read,
    Kind(Option<ActivityKind>),
    Repo(Option<String>),
    /// Another page, counted from 1.
    Page(usize),
    /// A row's page.
    Open(String),
    Settings,
}

type Reading = Receiver<Result<ActivityAnswer, String>>;

/// What the window keeps of Activity: the last answer and why a read failed, what it was asked, whether "Models this week"
/// is open, the one read in flight, and the sidebar view's own read. Nothing here is saved.
pub struct ActivityState {
    pub answer: Option<ActivityAnswer>,
    pub failed: Option<String>,
    pub ask: ActivityAsk,
    /// The "Models this week" fold: open at start, and kept as you leave it through each read.
    pub models_open: bool,
    /// The sidebar's view: its own read of the newest page.
    pub newest: Newest,
    reading: Option<Reading>,
    /// A read asked for while another ran: it goes out when that one is in, so it asks what was picked meanwhile.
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
            newest: Newest::default(),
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

    /// Reads the page asked for. Asked while one runs, it reads again when that one is in.
    pub fn read(&mut self, prw: &dyn Prw) {
        if self.reading.is_some() {
            self.again = true;
        } else {
            self.reading = Some(prw.activity(self.ask.clone()));
        }
    }

    /// Reads once as Activity comes into view.
    pub fn opened(&mut self, prw: &dyn Prw, shown: bool) {
        if shown && !self.was_shown {
            self.read(prw);
        }
        self.was_shown = shown;
    }

    /// A kind picked: its first page.
    pub fn pick_kind(&mut self, prw: &dyn Prw, kind: Option<ActivityKind>) {
        self.ask.kind = kind;
        self.ask.page = 1;
        self.read(prw);
    }

    /// A repo picked: its first page.
    pub fn pick_repo(&mut self, prw: &dyn Prw, repo: Option<String>) {
        self.ask.repo = repo;
        self.ask.page = 1;
        self.read(prw);
    }

    /// A page picked, counted from 1.
    pub fn page(&mut self, prw: &dyn Prw, page: usize) {
        self.ask.page = page.max(1);
        self.read(prw);
    }

    /// Takes the answer that has come. A failed read keeps the last rows. The page `prw` answered stays the page asked,
    /// unless another read waits: `prw` clamps a page past the last, and a later pick must not be undone by an older answer.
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

/// What the sidebar's Activity view keeps: the newest page with no filter, read apart from the tab's page, so a kind or a
/// page picked in the tab does not change what the view lists. A failed read keeps the last rows.
#[derive(Default)]
pub struct Newest {
    pub answer: Option<ActivityAnswer>,
    reading: Option<Reading>,
    was_shown: bool,
}

impl Newest {
    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    /// Reads the newest page once as the view comes into sight, and not again while it stays: each read of Activity works
    /// out "Models this week" from the logs of the week's sessions. Nothing while a read runs.
    pub fn opened(&mut self, prw: &dyn Prw, shown: bool) {
        if shown && !self.was_shown && self.reading.is_none() {
            self.reading = Some(prw.activity(ActivityAsk::default()));
        }
        self.was_shown = shown;
    }

    /// Takes the answer that has come.
    pub fn poll(&mut self) {
        let Some(receiver) = &self.reading else {
            return;
        };
        match receiver.try_recv() {
            Err(TryRecvError::Empty) => {}
            Ok(Ok(answer)) => {
                self.reading = None;
                self.answer = Some(answer);
            }
            Ok(Err(_)) | Err(TryRecvError::Disconnected) => self.reading = None,
        }
    }
}

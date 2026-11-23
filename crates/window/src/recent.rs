// The Recent pane's data: the wire types of `GET /api/recent` (what happened, five a page, newest first, narrowed to the repo
// picked) and the state that asks for it. `prw` words each line (a file's path cut to its file's name), pages it and clamps
// the page; the window draws its kinds as the page did and keeps the page across reads.
use crate::myprs::null_default;
use crate::prw::Prw;
use crate::query::Query;
use prw_ui::icons::Icon;
use prw_ui::theme::Tone;
use serde::Deserialize;
use std::sync::mpsc::{Receiver, TryRecvError};

/// The kinds of line, as the page's `KIND` table drew them: an icon and a colour each.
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
    /// The kind a word of `prw` names; a word this window does not know is Other.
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

/// Who did it: shown after the time ("· by James Okafor") unless the words already name them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Doer {
    #[serde(deserialize_with = "null_default")]
    pub login: String,
    pub name: Option<String>,
    /// The line's words already name them.
    #[serde(deserialize_with = "null_default")]
    pub said: bool,
}

/// One line of Recent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RecentItem {
    /// When it happened, as `prw` keeps it.
    #[serde(deserialize_with = "null_default")]
    pub at: String,
    #[serde(deserialize_with = "null_default")]
    pub kind: String,
    /// What it says, a file's path cut to the file's name.
    #[serde(deserialize_with = "null_default")]
    pub what: String,
    /// The whole text, when `what` cut something.
    pub full: Option<String>,
    /// The PR's address on GitHub.
    pub url: Option<String>,
    pub author: Option<Doer>,
}

impl RecentItem {
    pub fn kind(&self) -> RecentKind {
        RecentKind::of(&self.kind)
    }

    /// The line under the words: the time and how long ago, and who did it unless the words name them.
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

/// The whole `GET /api/recent` answer.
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

/// What Recent is asked for: a repo to narrow to (None for all), and the page counted from 1.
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
    /// The address's query: the repo when it is set, and the page.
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

/// What the window keeps of Recent: the last answer and why a read failed, what it was asked and the one read in flight.
#[derive(Default)]
pub struct RecentState {
    pub answer: Option<RecentAnswer>,
    pub failed: Option<String>,
    pub ask: RecentAsk,
    reading: Option<Reading>,
    /// A read asked for while another ran: it goes out when that one is in, so it asks what was picked meanwhile.
    again: bool,
    was_shown: bool,
}

impl RecentState {
    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    /// Reads the page asked for. Asked while one runs, it reads again when that one is in.
    pub fn read(&mut self, prw: &dyn Prw) {
        if self.reading.is_some() {
            self.again = true;
        } else {
            self.reading = Some(prw.recent(self.ask.clone()));
        }
    }

    /// Reads once as Recent comes into view, and again when another repo is picked: its first page.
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

    /// A page picked, counted from 1.
    pub fn page(&mut self, prw: &dyn Prw, page: usize) {
        self.ask.page = page.max(1);
        self.read(prw);
    }

    /// Takes the answer that has come. A failed read keeps the last lines. The page `prw` answered becomes the page asked
    /// (a page past the last falls to it), unless another read waits: a later pick must not be undone by an older answer.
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

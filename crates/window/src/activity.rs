use crate::prw::Prw;
use crate::reading::Reading;
use crate::toolfeed::Presses;
pub use prw_answers::activity::{
    ActivityAnswer, ActivityAsk, ActivityKind, ActivityRow, ModelLine, RowGo,
};
use prw_ui::icons::Icon;
use prw_ui::theme::Tone;

pub trait ActivityKindUi {
    fn icon(self) -> Icon;
    fn tone(self) -> Tone;
}

impl ActivityKindUi for ActivityKind {
    fn icon(self) -> Icon {
        match self {
            ActivityKind::Guard => Icon::Cross,
            ActivityKind::Review => Icon::PullRequest,
            ActivityKind::Update => Icon::Refresh,
            ActivityKind::Config => Icon::Gear,
            ActivityKind::Press => Icon::Check,
            ActivityKind::Learned => Icon::Activity,
        }
    }

    fn tone(self) -> Tone {
        match self {
            ActivityKind::Guard => Tone::Muted,
            ActivityKind::Review | ActivityKind::Learned => Tone::Blue,
            ActivityKind::Update => Tone::Green,
            ActivityKind::Config | ActivityKind::Press => Tone::Plain,
        }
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
    presses: Presses<String>,
    was_shown: bool,
}

impl Default for ActivityState {
    fn default() -> Self {
        ActivityState {
            ask: ActivityAsk::default(),
            models_open: false,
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
        let rev_id = rev_id.to_string();
        self.presses
            .send(&format!("undo {rev_id}"), || prw.undo_learned(rev_id));
    }

    pub fn promote_learned(&mut self, rev_id: &str, accept: bool, prw: &dyn Prw) {
        let rev_id = rev_id.to_string();
        self.presses.send(&format!("promote {rev_id}"), || {
            prw.promote_learned(rev_id, accept)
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
        for (_, result) in self.presses.poll() {
            match result {
                Ok(_) => {
                    self.reading.set_failed(None);
                    self.read(prw);
                }
                Err(why) => {
                    self.reading.set_failed(Some(why));
                }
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

use crate::prw::Prw;
use crate::reading::Reading;
use crate::recentpane::RecentGo;
pub use prw_answers::recent::{Doer, RecentAnswer, RecentAsk, RecentItem, RecentKind};
use prw_ui::icons::Icon;
use prw_ui::theme::Tone;

pub trait RecentKindUi {
    fn icon(self) -> Icon;
    fn tone(self) -> Tone;
}

impl RecentKindUi for RecentKind {
    fn icon(self) -> Icon {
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

    fn tone(self) -> Tone {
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

pub trait RecentItemUi {
    fn when(&self, now: i64) -> String;
}

impl RecentItemUi for RecentItem {
    fn when(&self, now: i64) -> String {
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

#[derive(Default)]
pub struct RecentState {
    pub ask: RecentAsk,
    reading: Reading<RecentAnswer>,
    was_shown: bool,
}

impl RecentState {
    pub fn answer(&self) -> Option<&RecentAnswer> {
        self.reading.answer()
    }

    pub fn failed(&self) -> Option<&str> {
        self.reading.failed()
    }

    pub fn read(&mut self, prw: &dyn Prw) {
        self.reading
            .ask_as("Reading Recent", || prw.recent(self.ask.clone()));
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
        let page = page.max(1);
        if self.reading.is_reading() && self.reading.failed().is_none() && self.ask.page == page {
            return;
        }
        self.ask.page = page;
        self.reading.clear_failed();
        self.reading
            .replace_as("Reading Recent", prw.recent(self.ask.clone()));
    }

    pub fn go(&mut self, go: RecentGo, prw: &dyn Prw) -> bool {
        match go {
            RecentGo::Page(page) => {
                self.page(prw, page);
                false
            }
            RecentGo::Update => true,
        }
    }

    pub fn poll_pane(&mut self, prw: &dyn Prw, shown: bool, repo: Option<&str>) {
        self.opened(prw, shown, repo);
        self.poll(prw);
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        let again = self.reading.has_again();
        if let Some(answer) = self.reading.poll(|| prw.recent(self.ask.clone())) {
            if !again {
                self.ask.page = answer.page.max(1);
            }
        }
    }
}

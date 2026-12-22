use crate::ask::Ask;
use crate::copylink::CopyLink;
use crate::did::DidPanel;
use crate::inplace::InPlace;
use crate::mergedview::MergedGo;
use crate::pending::{Listed, Pending};
use crate::prw::{CardAction, Prw};
use crate::reading::Reading;
use crate::reviewask::ReviewAsk;
use crate::reviewnow::ReviewNow;
use crate::reviewspane::ReviewsGo;
use crate::sessions::Watch;
use eframe::egui::Ui;
pub use prw_answers::reviews::{
    Approve, Bands, CardGo, CardPill, CardPress, CardRun, CardTone, Checks, Held, MorePill,
    PassState, PillItem, QueuedLine, ReviewBand, ReviewCard, ReviewRow, ReviewStage, Reviews,
    RowKind, RunTone, Said, StageAt,
};
use prw_ui::theme::Tone;
use prw_ui::widgets::{self, Mark};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;

pub const REVIEWS_EVERY: f64 = 10.0;

pub trait RowKindUi {
    fn mark(self) -> Mark;
    fn tone(self) -> Tone;
}

impl RowKindUi for RowKind {
    fn mark(self) -> Mark {
        match self {
            RowKind::You => Mark::Ring(Tone::Amber),
            RowKind::Run => Mark::Ring(Tone::Blue),
            RowKind::Fix => Mark::Diamond,
            RowKind::Idle => Mark::Hollow,
        }
    }

    fn tone(self) -> Tone {
        match self {
            RowKind::You => Tone::Amber,
            RowKind::Run => Tone::Blue,
            RowKind::Fix => Tone::Red,
            RowKind::Idle => Tone::Muted,
        }
    }
}

pub trait RunToneUi {
    fn tone(self) -> Option<Tone>;
}

impl RunToneUi for RunTone {
    fn tone(self) -> Option<Tone> {
        match self {
            RunTone::Slow | RunTone::Paused => Some(Tone::Amber),
            RunTone::Stuck => Some(Tone::Red),
            RunTone::Calm => None,
        }
    }
}

pub trait CardToneUi {
    fn tone(self) -> Tone;
    fn pill(self) -> Tone;
}

impl CardToneUi for CardTone {
    fn tone(self) -> Tone {
        match self {
            CardTone::Blue => Tone::Blue,
            CardTone::Green => Tone::Green,
            CardTone::Amber => Tone::Amber,
            CardTone::Red => Tone::Red,
            CardTone::Plain => Tone::Plain,
            CardTone::Muted => Tone::Muted,
        }
    }

    fn pill(self) -> Tone {
        match self {
            CardTone::Blue => Tone::Blue,
            CardTone::Green => Tone::Green,
            CardTone::Amber => Tone::Amber,
            CardTone::Red => Tone::Red,
            CardTone::Plain | CardTone::Muted => Tone::Muted,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeldGo {
    Copy(String),
    Mine(String),
}

pub struct HeldView;

impl HeldView {
    pub fn links(held: &Held, ui: &mut Ui, pending: &Pending, list: Listed) -> Option<HeldGo> {
        let mut go = None;
        let copy = CopyLink::show(ui, &held.key, &held.copy.words).on_hover_text(&held.copy.tip);
        if copy.clicked() {
            go = Some(HeldGo::Copy(held.prompt.clone()));
        }
        let action = CardAction::HeldMine {
            key: held.key.clone(),
        };
        let place = InPlace::listed(pending, &action, list);
        let mine = !place.draw(ui)
            && widgets::link(ui, &held.mine.words, false)
                .on_hover_text(&held.mine.tip)
                .clicked();
        place.reason(ui);
        if mine {
            go = Some(HeldGo::Mine(held.key.clone()));
        }
        go
    }
}

pub trait ReviewRowUi {
    fn words_tone(&self) -> Tone;
}

impl ReviewRowUi for ReviewRow {
    fn words_tone(&self) -> Tone {
        self.tone.tone().unwrap_or_else(|| self.mark.tone())
    }
}

#[derive(Default)]
pub struct ReviewsState {
    reading: Reading<Reviews>,
    picked: Option<String>,
    all_checks: HashSet<String>,
    shown_bands: RefCell<HashSet<String>>,
    reveal: Option<String>,
    reading_after_link: bool,
    scroll_to: Cell<Option<String>>,
    pub now: ReviewNow,
    next: f64,
}

impl ReviewsState {
    pub fn answer(&self) -> Option<&Reviews> {
        self.reading.answer()
    }

    pub fn failed(&self) -> Option<&str> {
        self.reading.failed()
    }

    pub fn set_answer(&mut self, answer: Option<Reviews>) {
        self.reading.set_answer(answer);
    }

    pub fn is_reading(&self) -> bool {
        self.reading.is_reading()
    }

    fn ask(&mut self, prw: &dyn Prw) {
        if !self.reading.is_reading() {
            self.reading_after_link = self.reveal.is_some();
            self.reading.replace_as("Reading PR reviews", prw.reviews());
        }
    }

    pub fn refresh(&mut self, prw: &dyn Prw) {
        self.reading.mark_again();
        self.ask(prw);
    }

    pub fn poll(&mut self, prw: &dyn Prw, now: f64, shown: bool) -> bool {
        let was_reading = self.reading.is_reading();
        let landed = if let Some(answer) = self.reading.poll_once() {
            self.now.settle(answer);
            true
        } else {
            false
        };
        if landed && self.reading_after_link {
            self.reveal_wanted();
        }
        if was_reading && !self.reading.is_reading() {
            self.next = now + REVIEWS_EVERY;
        }
        if self.reading.has_again() || (!self.reading.is_reading() && shown && now >= self.next) {
            self.ask(prw);
        }
        landed && !self.reading.is_reading()
    }

    pub fn next_wait(&self, now: f64, shown: bool) -> Option<f64> {
        shown.then(|| {
            if self.reading.is_reading() {
                REVIEWS_EVERY
            } else {
                (self.next - now).max(0.0)
            }
        })
    }

    pub fn read_after_press(&mut self, prw: &dyn Prw) {
        self.reading.cancel();
        self.refresh(prw);
    }

    pub fn pick(&mut self, key: &str) {
        self.picked = Some(key.to_string());
    }

    pub fn unpick(&mut self) {
        self.picked = None;
    }

    pub fn lists(&self, key: &str) -> bool {
        self.answer()
            .is_some_and(|answer| answer.row_of(key).is_some())
    }

    pub fn is_unknown(&self) -> bool {
        self.failed().is_some()
            || self
                .answer()
                .is_none_or(|answer| answer.band.loading.is_some())
    }

    pub fn picked(&self) -> Option<&str> {
        self.picked.as_deref()
    }

    pub fn picked_row(&self) -> Option<&ReviewRow> {
        self.answer()?.row_of(self.picked()?)
    }

    pub fn show(&mut self, key: &str) {
        self.pick(key);
        self.reveal = Some(key.to_string());
        self.scroll_to.set(None);
        self.reading.mark_again();
    }

    fn reveal_wanted(&mut self) {
        let Some(key) = self.reveal.take() else {
            return;
        };
        let band = self.answer().and_then(|answer| {
            let mut bands = answer.band.bands.iter();
            bands.find(|b| b.rows.iter().any(|r| r.key == key))
        });
        if let Some(band) = band {
            self.shown_bands.borrow_mut().insert(band.name.clone());
            self.scroll_to.set(Some(key));
        }
    }

    pub fn take_shown_band(&self, name: &str) -> bool {
        self.shown_bands.borrow_mut().remove(name)
    }

    pub fn takes_scroll(&self, key: &str) -> bool {
        let wanted = self.scroll_to.take();
        let mine = wanted.as_deref() == Some(key);
        if !mine {
            self.scroll_to.set(wanted);
        }
        mine
    }

    pub fn shows_all_checks(&self, key: &str) -> bool {
        self.all_checks.contains(key)
    }

    pub fn flip_checks(&mut self, key: &str) {
        if !self.all_checks.remove(key) {
            self.all_checks.insert(key.to_string());
        }
    }

    pub fn go(&mut self, go: ReviewsGo, prw: &dyn Prw) -> Option<ReviewsOut> {
        match go {
            ReviewsGo::Refresh => {
                self.refresh(prw);
                None
            }
            ReviewsGo::Pick { key } => {
                self.pick(&key);
                None
            }
            ReviewsGo::OpenDetail { key } => {
                self.pick(&key);
                Some(ReviewsOut::OpenDetail)
            }
            ReviewsGo::Checks { key } => {
                self.flip_checks(&key);
                None
            }
            ReviewsGo::CheckNow => Some(ReviewsOut::CheckNow),
            ReviewsGo::Card(action) => Some(ReviewsOut::Card(action)),
            ReviewsGo::AskNow(ask) => Some(ReviewsOut::AskNow(ask)),
            ReviewsGo::Copy(prompt) => Some(ReviewsOut::Copy(prompt)),
            ReviewsGo::Ask(ask) => Some(ReviewsOut::Ask(ask)),
            ReviewsGo::Watch(watch) => Some(ReviewsOut::Watch(watch)),
            ReviewsGo::Stages { key } => Some(ReviewsOut::Stages(key)),
            ReviewsGo::Did {
                repo,
                number,
                panel,
            } => Some(ReviewsOut::Did {
                repo,
                number,
                panel,
            }),
            ReviewsGo::Merged(go) => Some(ReviewsOut::Merged(go)),
        }
    }
}

pub enum ReviewsOut {
    CheckNow,
    OpenDetail,
    Card(CardAction),
    AskNow(ReviewAsk),
    Copy(String),
    Ask(Ask),
    Watch(Watch),
    Stages(String),
    Did {
        repo: String,
        number: prw_types::PrNumber,
        panel: Box<DidPanel>,
    },
    Merged(MergedGo),
}

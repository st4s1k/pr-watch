use crate::ask::Ask;
use crate::autoreview::AutoReviewLine;
use crate::blockedline::BlockedLine;
use crate::copylink::CopyLink;
use crate::did::DidPanel;
use crate::inplace::InPlace;
use crate::lastread::LastRead;
use crate::mergedview::MergedGo;
use crate::myprs::{null_default, Cover, Run};
use crate::pending::{Listed, Pending};
use crate::prw::{CardAction, Prw};
use crate::reading::Reading;
use crate::reviewask::ReviewAsk;
use crate::reviewnow::ReviewNow;
use crate::reviewspane::ReviewsGo;
use crate::sessions::Watch;
use eframe::egui::Ui;
use prw_types::clock;
use prw_ui::theme::Tone;
use prw_ui::widgets::{self, Mark};
use serde::Deserialize;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;

pub const REVIEWS_EVERY: f64 = 10.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RowKind {
    You,
    Run,
    Fix,
    #[default]
    #[serde(other)]
    Idle,
}

impl RowKind {
    pub fn mark(self) -> Mark {
        match self {
            RowKind::You => Mark::Ring(Tone::Amber),
            RowKind::Run => Mark::Ring(Tone::Blue),
            RowKind::Fix => Mark::Diamond,
            RowKind::Idle => Mark::Hollow,
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            RowKind::You => Tone::Amber,
            RowKind::Run => Tone::Blue,
            RowKind::Fix => Tone::Red,
            RowKind::Idle => Tone::Muted,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunTone {
    Slow,
    Stuck,
    Paused,
    #[default]
    #[serde(other)]
    Calm,
}

impl RunTone {
    pub fn tone(self) -> Option<Tone> {
        match self {
            RunTone::Slow | RunTone::Paused => Some(Tone::Amber),
            RunTone::Stuck => Some(Tone::Red),
            RunTone::Calm => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Checks {
    Green,
    Red,
    #[default]
    #[serde(other)]
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CardTone {
    Blue,
    Green,
    Amber,
    Red,
    Plain,
    #[default]
    #[serde(other)]
    Muted,
}

impl CardTone {
    pub fn tone(self) -> Tone {
        match self {
            CardTone::Blue => Tone::Blue,
            CardTone::Green => Tone::Green,
            CardTone::Amber => Tone::Amber,
            CardTone::Red => Tone::Red,
            CardTone::Plain => Tone::Plain,
            CardTone::Muted => Tone::Muted,
        }
    }

    pub fn pill(self) -> Tone {
        match self {
            CardTone::Blue => Tone::Blue,
            CardTone::Green => Tone::Green,
            CardTone::Amber => Tone::Amber,
            CardTone::Red => Tone::Red,
            CardTone::Plain | CardTone::Muted => Tone::Muted,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Said {
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: CardTone,
    #[serde(deserialize_with = "null_default")]
    pub tip: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CardPill {
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: CardTone,
    pub url: Option<String>,
    #[serde(deserialize_with = "null_default")]
    pub tip: String,
    #[serde(deserialize_with = "null_default")]
    pub busy: bool,
    #[serde(deserialize_with = "null_default")]
    pub folded: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MorePill {
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    #[serde(deserialize_with = "null_default")]
    pub less: String,
    #[serde(deserialize_with = "null_default")]
    pub tip: String,
    #[serde(deserialize_with = "null_default")]
    pub less_tip: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: CardTone,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Approve {
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    #[serde(deserialize_with = "null_default")]
    pub tip: String,
    #[serde(deserialize_with = "null_default")]
    pub head: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CardGo {
    #[serde(rename = "do", deserialize_with = "null_default")]
    pub does: String,
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    #[serde(deserialize_with = "null_default")]
    pub tip: String,
    #[serde(deserialize_with = "null_default")]
    pub off: bool,
    #[serde(deserialize_with = "null_default")]
    pub asks: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CardPress {
    #[serde(rename = "do", deserialize_with = "null_default")]
    pub does: String,
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    #[serde(deserialize_with = "null_default")]
    pub tip: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct QueuedLine {
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    #[serde(deserialize_with = "null_default")]
    pub spin: bool,
    pub held: Option<Held>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Held {
    #[serde(deserialize_with = "null_default")]
    pub prompt: String,
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub copy: Said,
    #[serde(deserialize_with = "null_default")]
    pub mine: Said,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeldGo {
    Copy(String),
    Mine(String),
}

impl Held {
    pub fn links(&self, ui: &mut Ui, pending: &Pending, list: Listed) -> Option<HeldGo> {
        let mut go = None;
        let copy = CopyLink::show(ui, &self.key, &self.copy.words).on_hover_text(&self.copy.tip);
        if copy.clicked() {
            go = Some(HeldGo::Copy(self.prompt.clone()));
        }
        let action = CardAction::HeldMine {
            key: self.key.clone(),
        };
        let place = InPlace::listed(pending, &action, list);
        let mine = !place.draw(ui)
            && widgets::link(ui, &self.mine.words, false)
                .on_hover_text(&self.mine.tip)
                .clicked();
        place.reason(ui);
        if mine {
            go = Some(HeldGo::Mine(self.key.clone()));
        }
        go
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CardRun {
    #[serde(deserialize_with = "null_default")]
    pub meta: Vec<Said>,
    #[serde(flatten)]
    pub run: Run,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StageAt {
    Review,
    Verdict,
    Merge,
    #[default]
    #[serde(other)]
    Queued,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ReviewStage {
    #[serde(deserialize_with = "null_default")]
    pub at: StageAt,
    #[serde(deserialize_with = "null_default")]
    pub verdict: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: CardTone,
    #[serde(deserialize_with = "null_default")]
    pub live: bool,
    #[serde(deserialize_with = "null_default")]
    pub done: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ReviewCard {
    #[serde(deserialize_with = "null_default")]
    pub pills: Vec<CardPill>,
    pub more: Option<MorePill>,
    #[serde(deserialize_with = "null_default")]
    pub notes: String,
    #[serde(deserialize_with = "null_default")]
    pub line: Vec<Said>,
    #[serde(deserialize_with = "null_default")]
    pub session: Vec<Said>,
    #[serde(deserialize_with = "null_default")]
    pub gone: String,
    pub approve: Option<Approve>,
    pub run: Option<CardRun>,
    pub did: Option<DidPanel>,
    pub go: Option<CardGo>,
    pub resume: Option<CardGo>,
    pub queued: Option<QueuedLine>,
    pub quiet: Option<CardPress>,
    #[serde(deserialize_with = "null_default")]
    pub stops: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub stamp: String,
    #[serde(rename = "autoReview")]
    pub auto_review: Option<AutoReviewLine>,
    #[serde(rename = "mergeAfter")]
    pub merge_after: Option<BlockedLine>,
    pub stage: Option<ReviewStage>,
}

impl ReviewCard {
    pub fn pill_line(&self, all: bool) -> Vec<PillItem<'_>> {
        let last_folded = self.pills.iter().rposition(|pill| pill.folded);
        let mut line = Vec::new();
        for (at, pill) in self.pills.iter().enumerate() {
            if all || !pill.folded {
                line.push(PillItem::Pill(pill));
            }
            if last_folded == Some(at) {
                line.extend(self.more.as_ref().map(PillItem::More));
            }
        }
        line
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum PillItem<'a> {
    Pill(&'a CardPill),
    More(&'a MorePill),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PassState {
    #[serde(deserialize_with = "null_default")]
    pub state: String,
    pub since: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ReviewRow {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub repo: String,
    #[serde(deserialize_with = "null_default")]
    pub number: prw_types::PrNumber,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub url: String,
    #[serde(deserialize_with = "null_default")]
    pub author: String,
    #[serde(rename = "authorName", deserialize_with = "null_default")]
    pub author_name: String,
    pub lines: Option<u32>,
    #[serde(deserialize_with = "null_default")]
    pub mark: RowKind,
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: RunTone,
    pub at: Option<String>,
    #[serde(deserialize_with = "null_default")]
    pub old: bool,
    #[serde(rename = "lastRead")]
    pub last_read: Option<LastRead>,
    #[serde(deserialize_with = "null_default")]
    pub checks: Checks,
    pub pass: Option<PassState>,
    pub tag: Option<Said>,
    #[serde(rename = "canMove", deserialize_with = "null_default")]
    pub can_move: bool,
    pub card: Option<ReviewCard>,
}

impl ReviewRow {
    pub fn age(&self, now: i64) -> Option<String> {
        let at = self.at.as_deref().and_then(clock::parse)?;
        Some(clock::span((now - at).max(0)))
    }

    pub fn size(&self) -> Option<String> {
        self.lines.map(|lines| format!("{lines} lines"))
    }

    pub fn by(&self) -> Option<&str> {
        [self.author_name.as_str(), self.author.as_str()]
            .into_iter()
            .find(|name| !name.is_empty())
    }

    pub fn words_tone(&self) -> Tone {
        self.tone.tone().unwrap_or_else(|| self.mark.tone())
    }

    pub fn label(&self) -> String {
        format!("{}, #{}, {}", self.title, self.number, self.words)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ReviewBand {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub count: usize,
    #[serde(deserialize_with = "null_default")]
    pub needs: usize,
    #[serde(deserialize_with = "null_default")]
    pub said: String,
    #[serde(deserialize_with = "null_default")]
    pub empty: String,
    #[serde(deserialize_with = "null_default")]
    pub folded: bool,
    #[serde(deserialize_with = "null_default")]
    pub rows: Vec<ReviewRow>,
}

impl ReviewBand {
    pub fn count_words(&self) -> String {
        match self.count {
            0 => String::new(),
            count => count.to_string(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Bands {
    #[serde(deserialize_with = "null_default")]
    pub bands: Vec<ReviewBand>,
    pub loading: Option<String>,
    pub none: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Reviews {
    #[serde(deserialize_with = "null_default")]
    pub band: Bands,
    pub cover: Option<Cover>,
}

impl Reviews {
    pub fn parse(body: &str) -> Result<Reviews, serde_json::Error> {
        serde_json::from_str(body)
    }

    pub fn count(&self) -> usize {
        self.band.bands.iter().map(|band| band.count).sum()
    }

    pub fn row_of(&self, key: &str) -> Option<&ReviewRow> {
        let mut rows = self.band.bands.iter().flat_map(|band| &band.rows);
        rows.find(|row| row.key == key)
    }

    pub fn card_of(&self, key: &str) -> Option<&ReviewCard> {
        self.row_of(key)?.card.as_ref()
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

    pub fn answer_mut(&mut self) -> Option<&mut Reviews> {
        self.reading.answer_mut()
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
            if band.folded {
                self.shown_bands.borrow_mut().insert(band.name.clone());
            }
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

use crate::copylink::CopyLink;
use crate::did::DidPanel;
use crate::inplace::InPlace;
use crate::myprs::{null_default, Cover, Run};
use crate::pending::{Listed, Pending};
use crate::prw::{CardAction, Prw};
use crate::reviewnow::ReviewNow;
use eframe::egui::Ui;
use prw_types::clock;
use prw_ui::theme::Tone;
use prw_ui::widgets::{self, Mark};
use serde::Deserialize;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::sync::mpsc::{Receiver, TryRecvError};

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
}

impl ReviewCard {
    pub fn is_empty(&self) -> bool {
        self.pills.is_empty()
            && self.notes.is_empty()
            && self.line.is_empty()
            && self.session.is_empty()
            && self.gone.is_empty()
            && self.approve.is_none()
            && self.run.is_none()
            && self.did.is_none()
            && self.go.is_none()
            && self.resume.is_none()
            && self.queued.is_none()
            && self.quiet.is_none()
            && self.stops.is_empty()
    }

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
    #[serde(deserialize_with = "null_default")]
    pub checks: Checks,
    pub pass: Option<PassState>,
    pub tag: Option<Said>,
    #[serde(rename = "opens", deserialize_with = "null_default")]
    pub opens_by_itself: bool,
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

    pub fn opens(&self) -> bool {
        self.card.as_ref().is_some_and(|card| !card.is_empty())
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
    pub closed: bool,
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

    pub fn card_of(&self, key: &str) -> Option<&ReviewCard> {
        let mut rows = self.band.bands.iter().flat_map(|band| &band.rows);
        rows.find(|row| row.key == key)?.card.as_ref()
    }
}

type Reading = Receiver<Result<Reviews, String>>;

#[derive(Default)]
pub struct ReviewsState {
    pub answer: Option<Reviews>,
    pub failed: Option<String>,
    reading: Option<Reading>,
    opened: HashSet<String>,
    closed_by_hand: HashSet<String>,
    all_checks: HashSet<String>,
    shown_bands: RefCell<HashSet<String>>,
    reveal: Option<String>,
    reading_after_link: bool,
    scroll_to: Cell<Option<String>>,
    pub now: ReviewNow,
    again: bool,
    next: f64,
}

impl ReviewsState {
    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    fn ask(&mut self, prw: &dyn Prw) {
        if self.reading.is_none() {
            self.again = false;
            self.reading_after_link = self.reveal.is_some();
            self.reading = Some(prw.reviews());
        }
    }

    pub fn refresh(&mut self, prw: &dyn Prw) {
        self.again = true;
        self.ask(prw);
    }

    pub fn poll(&mut self, prw: &dyn Prw, now: f64, shown: bool) -> bool {
        let mut landed = false;
        if let Some(receiver) = &self.reading {
            let result = match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    Some(Err("Reading PR reviews ended without an answer".into()))
                }
            };
            if let Some(result) = result {
                self.reading = None;
                self.next = now + REVIEWS_EVERY;
                match result {
                    Ok(answer) => {
                        landed = true;
                        self.failed = None;
                        self.now.settle(&answer);
                        self.answer = Some(answer);
                        if self.reading_after_link {
                            self.reveal_wanted();
                        }
                    }
                    Err(why) => self.failed = Some(why),
                }
            }
        }
        if self.again || (shown && now >= self.next) {
            self.ask(prw);
        }
        landed && self.reading.is_none()
    }

    pub fn next_wait(&self, now: f64, shown: bool) -> Option<f64> {
        shown.then(|| match self.reading {
            Some(_) => REVIEWS_EVERY,
            None => (self.next - now).max(0.0),
        })
    }

    pub fn read_after_press(&mut self, prw: &dyn Prw) {
        self.reading = None;
        self.refresh(prw);
    }

    fn default_open(&self, key: &str) -> bool {
        self.answer.as_ref().is_some_and(|answer| {
            answer.band.bands.iter().any(|band| {
                band.rows
                    .iter()
                    .any(|row| row.key == key && (!band.closed || row.opens_by_itself))
            })
        })
    }

    pub fn is_open_row(&self, band: &ReviewBand, row: &ReviewRow) -> bool {
        if !band.closed || row.opens_by_itself {
            !self.closed_by_hand.contains(&row.key)
        } else {
            self.opened.contains(&row.key)
        }
    }

    pub fn is_open(&self, key: &str) -> bool {
        if self.default_open(key) {
            !self.closed_by_hand.contains(key)
        } else {
            self.opened.contains(key)
        }
    }

    pub fn show(&mut self, key: &str) {
        self.opened.insert(key.to_string());
        self.closed_by_hand.remove(key);
        self.reveal = Some(key.to_string());
        self.scroll_to.set(None);
        self.again = true;
    }

    fn reveal_wanted(&mut self) {
        let Some(key) = self.reveal.take() else {
            return;
        };
        let band = self.answer.as_ref().and_then(|answer| {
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

    pub fn flip_open(&mut self, key: &str) {
        if self.default_open(key) {
            Self::flip(&mut self.closed_by_hand, key);
        } else {
            Self::flip(&mut self.opened, key);
        }
    }

    pub fn shows_all_checks(&self, key: &str) -> bool {
        self.all_checks.contains(key)
    }

    pub fn flip_checks(&mut self, key: &str) {
        Self::flip(&mut self.all_checks, key);
    }

    fn flip(keys: &mut HashSet<String>, key: &str) {
        if !keys.remove(key) {
            keys.insert(key.to_string());
        }
    }
}

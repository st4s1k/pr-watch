// The PR reviews pane's data: the wire types of `GET /api/reviews` (the open PRs of others in the bands `prw` works out,
// each PR as a row, with the offline cover) and the state that reads them. `prw` words each row (whose move it is, the
// state's words and how quiet its lock is) and keeps each band's fold; the window works out only how long a row waited.
use crate::myprs::{null_default, Cover, Run};
use crate::prw::Prw;
use crate::reviewnow::ReviewNow;
use eframe::egui::Ui;
use prw_core::clock;
use prw_ui::theme::{board::Tone as BoardTone, Tone};
use prw_ui::widgets::{self, Mark};
use serde::Deserialize;
use std::cell::Cell;
use std::collections::HashSet;
use std::sync::mpsc::{Receiver, TryRecvError};

/// How often the pane reads while it is on screen, in seconds, as My PRs does.
pub const REVIEWS_EVERY: f64 = 10.0;

/// Whose move a row is, as `prw` says it: yours, a review that runs, the author's with something to fix, or nobody's.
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
    /// The mark the toolkit draws: ringed amber for you, ringed blue for a review that runs, a red diamond for the author
    /// to fix, a hollow ring for nobody.
    pub fn mark(self) -> Mark {
        match self {
            RowKind::You => Mark::Ring(Tone::Amber),
            RowKind::Run => Mark::Ring(Tone::Blue),
            RowKind::Fix => Mark::Diamond,
            RowKind::Idle => Mark::Hollow,
        }
    }

    /// The colour of the state's words when its lock says nothing of its own: yours is amber, a review blue, a fix red.
    pub fn tone(self) -> Tone {
        match self {
            RowKind::You => Tone::Amber,
            RowKind::Run => Tone::Blue,
            RowKind::Fix => Tone::Red,
            RowKind::Idle => Tone::Muted,
        }
    }
}

/// How quiet a running review is, as `prw` says it: its lock is slow or stuck, or the pass is held by Pause.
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
    /// The colour of the state's words: amber for slow and paused, red for stuck, none for a calm one.
    pub fn tone(self) -> Option<Tone> {
        match self {
            RunTone::Slow | RunTone::Paused => Some(Tone::Amber),
            RunTone::Stuck => Some(Tone::Red),
            RunTone::Calm => None,
        }
    }
}

/// The checks mark after a title: green or red; none while they run or when there are none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Checks {
    Green,
    Red,
    #[default]
    #[serde(other)]
    None,
}

/// A colour `prw` names for a pill or a run of words of a card: a result's green, amber or red, a pill's plain, or muted
/// when it names none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CardTone {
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
            CardTone::Green => Tone::Green,
            CardTone::Amber => Tone::Amber,
            CardTone::Red => Tone::Red,
            CardTone::Plain => Tone::Plain,
            CardTone::Muted => Tone::Muted,
        }
    }

    /// The tone of a pill: a plain or muted one is the toolkit's plain pill.
    pub fn pill(self) -> BoardTone {
        match self {
            CardTone::Green => BoardTone::Good,
            CardTone::Amber => BoardTone::Warn,
            CardTone::Red => BoardTone::Bad,
            CardTone::Plain | CardTone::Muted => BoardTone::Plain,
        }
    }
}

/// One run of words of a card's line, with its hover text.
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

/// A pill under the row: stale main, a change request, a conflict, a failing check, the checks that run, the base branch or
/// the level. Its click opens its page when `prw` names one. A failing check past the third is `folded` under `more`.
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

/// The pill that shows or folds the failing checks past the third: "+2 more", then "Show less".
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MorePill {
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    #[serde(deserialize_with = "null_default")]
    pub less: String,
    /// The names of the folded checks, on hover.
    #[serde(deserialize_with = "null_default")]
    pub tip: String,
    #[serde(deserialize_with = "null_default")]
    pub less_tip: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: CardTone,
}

/// Approve, or Approve again: your approval, posted at the head `prw` names.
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

/// Review now, Go first or Queued, the bar's one review button: `does` is the press's word (`review-now`), `off` says it
/// is a word that cannot be pressed (Queued).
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

/// A press of a card `prw` offers by its button word: Move to Quiet, and Back to Your turn on a Quiet row.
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

/// The line `prw` gives a card whose review was asked for (Review now or Go first): when it starts, or why it cannot. `spin`
/// turns while it has nothing to wait for. `held` is for a pass a limit holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct QueuedLine {
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    #[serde(deserialize_with = "null_default")]
    pub spin: bool,
    pub held: Option<Held>,
}

/// What lets you carry on yourself while a limit of Settings › Usage holds the pass: the line a session of yours runs (Copy
/// as prompt) and the PR (Open in my session), each with the words and the hover text `prw` gives it.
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

/// What a held pass's link asks of the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeldGo {
    /// Copy as prompt: the line a session of yours runs, to the clipboard.
    Copy(String),
    /// Open in my session: your own session on the PR `key`, started with that line.
    Mine(String),
}

impl Held {
    /// Draws the two links in the line `ui` lays out, each with the words and the hover text `prw` gave it, and gives the
    /// one pressed. A card's "Review queued" line and a Review queue row draw them the same.
    pub fn links(&self, ui: &mut Ui) -> Option<HeldGo> {
        let mut go = None;
        let copy = widgets::link(ui, &self.copy.words, false).on_hover_text(&self.copy.tip);
        if copy.clicked() {
            go = Some(HeldGo::Copy(self.prompt.clone()));
        }
        let mine = widgets::link(ui, &self.mine.words, false).on_hover_text(&self.mine.tip);
        if mine.clicked() {
            go = Some(HeldGo::Mine(self.key.clone()));
        }
        go
    }
}

/// A review that runs on the PR: the line of its facts and what a running review draws.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CardRun {
    #[serde(deserialize_with = "null_default")]
    pub meta: Vec<Said>,
    #[serde(flatten)]
    pub run: Run,
}

/// The card that opens under a row: its pills, what the background does next, how the last review ended, the facts of its
/// session, Approve, and while a review runs its steps.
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
    /// Says a review dropped your approval: empty when none did.
    #[serde(deserialize_with = "null_default")]
    pub gone: String,
    pub approve: Option<Approve>,
    pub run: Option<CardRun>,
    /// Review now, Queued or Go first.
    pub go: Option<CardGo>,
    /// The line of a PR put in line.
    pub queued: Option<QueuedLine>,
    /// Move to Quiet.
    pub quiet: Option<CardPress>,
    /// What the card stands on (its turn, head, reason, whether it is queued and its review's words): a refusal of Review
    /// now holds while it stays the same.
    #[serde(deserialize_with = "null_default")]
    pub stamp: String,
}

impl ReviewCard {
    /// Nothing to show: opening it would draw no line.
    pub fn is_empty(&self) -> bool {
        self.pills.is_empty()
            && self.notes.is_empty()
            && self.line.is_empty()
            && self.session.is_empty()
            && self.gone.is_empty()
            && self.approve.is_none()
            && self.run.is_none()
            && self.go.is_none()
            && self.queued.is_none()
            && self.quiet.is_none()
    }

    /// The pills to draw in the order `prw` gave them, the failing checks past the third only while `all` of them show. The
    /// `more` pill stands where the folded checks end, as the page's `checkPills` puts it: right after the failing checks,
    /// before the checks that run, the base and the level.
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

/// One thing in a card's line of pills.
#[derive(Debug, PartialEq, Eq)]
pub enum PillItem<'a> {
    Pill(&'a CardPill),
    /// "+2 more", or "Show less" while every check shows.
    More(&'a MorePill),
}

/// One PR of someone else.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ReviewRow {
    /// `repo#number`: the PR's name on every page.
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub repo: String,
    #[serde(deserialize_with = "null_default")]
    pub number: u32,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub url: String,
    /// The author's login, and the name GitHub shows for it.
    #[serde(deserialize_with = "null_default")]
    pub author: String,
    #[serde(rename = "authorName", deserialize_with = "null_default")]
    pub author_name: String,
    pub lines: Option<u32>,
    #[serde(deserialize_with = "null_default")]
    pub mark: RowKind,
    /// The state's words: why it waits, or what the review that runs is doing.
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: RunTone,
    /// When it last moved (a running review: when its lock did), none when unknown and on a Quiet row, which shows no time.
    pub at: Option<String>,
    /// It has not moved for hours.
    #[serde(deserialize_with = "null_default")]
    pub old: bool,
    #[serde(deserialize_with = "null_default")]
    pub checks: Checks,
    /// The card that opens under the row; none on a Quiet row, which has no card.
    pub card: Option<ReviewCard>,
    /// Back to Your turn: only the Quiet row of a PR held by hand has it.
    pub back: Option<CardPress>,
}

impl ReviewRow {
    /// How long ago it moved, as every page says a span; none when `prw` knows no time.
    pub fn age(&self, now: i64) -> Option<String> {
        let at = self.at.as_deref().and_then(clock::parse)?;
        Some(clock::span((now - at).max(0)))
    }

    /// Who wrote it: the name GitHub shows, else the login; none when it names nobody.
    pub fn by(&self) -> Option<&str> {
        [self.author_name.as_str(), self.author.as_str()]
            .into_iter()
            .find(|name| !name.is_empty())
    }

    /// The colour of its words: its lock's when it is slow, stuck or paused, else its mark's.
    pub fn words_tone(&self) -> Tone {
        self.tone.tone().unwrap_or_else(|| self.mark.tone())
    }

    /// What a screen reader says of the row: the title, the PR's number and the state's words.
    pub fn label(&self) -> String {
        format!("{}, #{}, {}", self.title, self.number, self.words)
    }

    /// A click on the row opens its card: it has one with something to show.
    pub fn opens(&self) -> bool {
        self.card.as_ref().is_some_and(|card| !card.is_empty())
    }

    /// The title as the hover says it: with the size of the change.
    pub fn tip(&self) -> String {
        match self.lines {
            Some(lines) => format!("{} · {lines} lines", self.title),
            None => self.title.clone(),
        }
    }
}

/// One band: the PRs in one state, with its heading and whether it is folded.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ReviewBand {
    /// The name its fold is kept by: `me`, `ready`, `reviewing`, `queued`, `author`, `done` or `skipped`.
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub count: usize,
    /// What the heading says after it while folded: "nothing needs you".
    #[serde(deserialize_with = "null_default")]
    pub said: String,
    /// The words of the band while it is open and has no PR.
    #[serde(deserialize_with = "null_default")]
    pub empty: String,
    #[serde(deserialize_with = "null_default")]
    pub folded: bool,
    /// Its cards stay closed until a click opens one: only Your turn and Ready show theirs.
    #[serde(deserialize_with = "null_default")]
    pub closed: bool,
    #[serde(deserialize_with = "null_default")]
    pub rows: Vec<ReviewRow>,
}

impl ReviewBand {
    /// The count at the heading: none for an empty band.
    pub fn count_words(&self) -> String {
        match self.count {
            0 => String::new(),
            count => count.to_string(),
        }
    }
}

/// The bands in the order they stand, and why there is none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Bands {
    #[serde(deserialize_with = "null_default")]
    pub bands: Vec<ReviewBand>,
    /// Why there is no PR yet: the first check has not read the cards.
    pub loading: Option<String>,
    /// What to do while no repo is watched.
    pub none: Option<String>,
}

/// The whole `GET /api/reviews` answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Reviews {
    #[serde(deserialize_with = "null_default")]
    pub band: Bands,
    /// The cover over the list when every watched repo failed to read from GitHub.
    pub cover: Option<Cover>,
}

impl Reviews {
    pub fn parse(body: &str) -> Result<Reviews, serde_json::Error> {
        serde_json::from_str(body)
    }

    /// How many PRs of others are open, the number at the head.
    pub fn count(&self) -> usize {
        self.band.bands.iter().map(|band| band.count).sum()
    }

    /// The card of the row `key`, none when it has no row or no card.
    pub fn card_of(&self, key: &str) -> Option<&ReviewCard> {
        let mut rows = self.band.bands.iter().flat_map(|band| &band.rows);
        rows.find(|row| row.key == key)?.card.as_ref()
    }
}

type Reading = Receiver<Result<Reviews, String>>;

/// What the window keeps of PR reviews: the last answer, why a read failed and the one read in flight. Nothing here is
/// saved: `prw` keeps each band's fold.
#[derive(Default)]
pub struct ReviewsState {
    pub answer: Option<Reviews>,
    pub failed: Option<String>,
    reading: Option<Reading>,
    /// The rows whose card a click opened, by key, until the window ends (the page keeps them until a reload).
    opened: HashSet<String>,
    /// The rows whose card shows every failing check, by key.
    all_checks: HashSet<String>,
    /// The bands a link to a card opened though `prw` keeps them folded, by name, until a press on their heading (the page's
    /// `shown`). `prw` keeps no trace of it.
    shown_bands: HashSet<String>,
    /// The row a link wants in view, until an answer read after the link has come in: the answer held may be old (the pane
    /// reads only while it shows), and the PR may stand in another band now.
    reveal: Option<String>,
    /// Whether the read in flight started after a link asked for a row (`reveal`): only its answer says where that row is.
    reading_after_link: bool,
    /// The card a link wants in view: the pane scrolls to its row once it draws it, and takes the wish back.
    scroll_to: Cell<Option<String>>,
    /// The Review now presses: the ones in flight, and why one did not start its review.
    pub now: ReviewNow,
    /// A read asked for while another ran: it goes out when that one is in.
    again: bool,
    /// When the next read is due while the pane shows, on egui's clock.
    next: f64,
}

impl ReviewsState {
    /// Whether a read is in flight.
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

    /// The refresh icon, and Check now while the pane shows: reads again. While a read runs, it reads once that one is in.
    pub fn refresh(&mut self, prw: &dyn Prw) {
        self.again = true;
        self.ask(prw);
    }

    /// Takes the answer that has come. A failed read keeps the last rows. While the pane shows (`shown`) it reads as it
    /// comes on screen, and again every `REVIEWS_EVERY` seconds.
    pub fn poll(&mut self, prw: &dyn Prw, now: f64, shown: bool) {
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
    }

    /// Seconds until the next read is due by itself: while the pane shows and no read runs.
    pub fn next_wait(&self, now: f64, shown: bool) -> Option<f64> {
        (shown && self.reading.is_none()).then(|| (self.next - now).max(0.0))
    }

    /// A Review now press was answered: reads PR reviews again, for the card it changed. A read in flight left before `prw`
    /// answered, so its answer is let go: the first one that comes is of the card as `prw` left it.
    pub fn read_after_press(&mut self, prw: &dyn Prw) {
        self.reading = None;
        self.refresh(prw);
    }

    /// Whether a click opened the card of the row `key`.
    pub fn is_open(&self, key: &str) -> bool {
        self.opened.contains(key)
    }

    /// Shows the card of the row `key`, as a link to it from another pane asks: opens it and keeps it open, opens its band
    /// when `prw` keeps that folded, and has the pane scroll to it. The band and the place come from an answer read after
    /// the link, as the one held may be old (the pane reads only while it shows): a read is asked for at once, and a read
    /// in flight is not that one.
    pub fn show(&mut self, key: &str) {
        self.opened.insert(key.to_string());
        self.reveal = Some(key.to_string());
        self.scroll_to.set(None);
        self.again = true;
    }

    /// Opens, here only, the band that holds the row a link wants in view, as the page's `bandFold.want` does, and has the
    /// pane scroll to it. A row `prw` does not list in any band has nothing to show: the wish is let go.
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
                self.shown_bands.insert(band.name.clone());
            }
            self.scroll_to.set(Some(key));
        }
    }

    /// Whether the pane draws the band open: `prw` keeps it open, or a link to a card in it opened it.
    pub fn band_is_open(&self, band: &ReviewBand) -> bool {
        !band.folded || self.shown_bands.contains(&band.name)
    }

    /// A press on the heading of the band `name` sets it as `prw` keeps it: a link's opening is over.
    pub fn band_pressed(&mut self, name: &str) {
        self.shown_bands.remove(name);
    }

    /// Whether the row `key` is the one a link wants in view; the wish is taken back, as the pane scrolls once.
    pub fn takes_scroll(&self, key: &str) -> bool {
        let wanted = self.scroll_to.take();
        let mine = wanted.as_deref() == Some(key);
        if !mine {
            self.scroll_to.set(wanted);
        }
        mine
    }

    /// Opens the card of the row `key`, or folds it again.
    pub fn flip_open(&mut self, key: &str) {
        Self::flip(&mut self.opened, key);
    }

    /// Whether the card of the row `key` shows every failing check.
    pub fn shows_all_checks(&self, key: &str) -> bool {
        self.all_checks.contains(key)
    }

    /// Shows every failing check of the card of `key`, or only the first three again.
    pub fn flip_checks(&mut self, key: &str) {
        Self::flip(&mut self.all_checks, key);
    }

    fn flip(keys: &mut HashSet<String>, key: &str) {
        if !keys.remove(key) {
            keys.insert(key.to_string());
        }
    }

    /// A band's fold, to flip at once on a press: `true` while it is folded.
    pub fn fold_mut(&mut self, band: &str) -> Option<&mut bool> {
        let answer = self.answer.as_mut()?;
        let found = answer.band.bands.iter_mut().find(|one| one.name == band);
        found.map(|one| &mut one.folded)
    }
}

// The Sessions pane's data: the wire types of `GET /api/sessions` (every session PR Watch started, live or ended, any host
// no session owns, and the sessions you opened yourself) and of `GET /api/sessions/screen` (a session's screen as rows of
// runs), and the state that reads them. `prw` words each row (its name, what it is now, the tone of its dot) and each
// screen's colours; the window works out only how long a row ran.
use crate::myprs::FoldPress;
use crate::prw::{CardAction, Prw};
use prw_core::clock;
use prw_ui::theme::{TermHue, Tone};
use serde::Deserialize;
use std::sync::mpsc::{Receiver, TryRecvError};

/// How often the pane reads while it is on screen, in seconds.
pub const SESSIONS_EVERY: f64 = 5.0;

/// How often a live session's screen is read while its dialog is open, in seconds.
pub const SCREEN_EVERY: f64 = 2.0;

/// A session of PR Watch's that a card, a row or a review names so the window can show its screen: its id, and the name the
/// screen is titled by. Open terminal gives the one it names to the Sessions pane.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Watch {
    pub id: String,
    pub name: String,
}

/// One session as `prw` words it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SessionRow {
    /// The name its screen is asked by.
    pub id: String,
    /// Where it is and what it is: "api #212 · review".
    pub name: String,
    /// What it is now and since when: "running · started 14:41".
    pub facts: String,
    /// What it says it does and its newest tool call; empty for none.
    pub detail: String,
    /// The colour of its dot: red, grey, blue or green.
    pub tone: String,
    /// `running`, `open` or `ended`.
    pub state: String,
    /// What a session you opened yourself is called; empty for a session of PR Watch's. It has no screen to open.
    pub own: String,
    #[serde(rename = "startedAt")]
    pub started_at: Option<String>,
    #[serde(rename = "endedAt")]
    pub ended_at: Option<String>,
    /// What its watch says of it now, a line each.
    pub watchlog: Vec<String>,
    /// The PR of a review's row, which Stop and End session name; none for any other.
    pub repo: Option<String>,
    pub pr: Option<u32>,
    /// What can be pressed on it, in the order they stand: Stop, End session, Export, End it. A session of yours has none.
    pub presses: Vec<FoldPress>,
}

impl SessionRow {
    pub fn tone(&self) -> Tone {
        match &*self.tone {
            "red" => Tone::Red,
            "grey" => Tone::Muted,
            "blue" => Tone::Blue,
            "green" => Tone::Green,
            _ => Tone::Plain,
        }
    }

    /// The press `prw` offered on this row, as the action the window sends.
    pub fn action(&self, press: &FoldPress) -> CardAction {
        CardAction::Session {
            id: self.id.clone(),
            repo: self.repo.clone(),
            pr: self.pr,
            word: press.word.clone(),
        }
    }

    /// Whether a click opens its screen: a session of yours is not PR Watch's to show.
    pub fn opens(&self) -> bool {
        self.own.is_empty()
    }

    /// How long it ran as every page says a span: from its start to its end, or to `now` while it lives. Empty when its
    /// times do not read.
    pub fn ran(&self, now: i64) -> String {
        let at = |stamp: &Option<String>| stamp.as_deref().and_then(clock::parse);
        let end = if self.state == "ended" {
            at(&self.ended_at)
        } else {
            Some(now)
        };
        match (at(&self.started_at), end) {
            (Some(start), Some(end)) => clock::span(end - start),
            _ => String::new(),
        }
    }

    /// What it says it does. A session of yours says nothing: `prw` gives its name and folder as its detail, and its name
    /// holds them already.
    fn does(&self) -> &str {
        if self.opens() {
            &self.detail
        } else {
            ""
        }
    }

    pub fn under_name(&self) -> impl Iterator<Item = &str> {
        [self.facts.as_str(), self.does()]
            .into_iter()
            .chain(self.watchlog.iter().map(String::as_str))
            .filter(|line| !line.is_empty())
    }

    /// What a screen reader says of the row: its name, what it is now and what it does.
    pub fn label(&self) -> String {
        [self.name.as_str(), &self.facts, self.does()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// The whole `GET /api/sessions` answer: one page of rows, with the counts of the whole list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SessionsAnswer {
    pub rows: Vec<SessionRow>,
    pub page: usize,
    pub pages: usize,
    pub total: usize,
    /// How many sessions run now, yours aside.
    pub live: usize,
    /// How many of them no session of PR Watch owns.
    pub rogue: usize,
    /// The file the records are kept in.
    pub path: String,
}

impl SessionsAnswer {
    pub fn parse(body: &str) -> Result<SessionsAnswer, serde_json::Error> {
        serde_json::from_str(body)
    }

    /// "3 live sessions": the line over the list, and the status bar's count.
    pub fn live_words(&self) -> String {
        format!(
            "{} live session{}",
            self.live,
            if self.live == 1 { "" } else { "s" }
        )
    }

    /// The status bar item's name for a screen reader: "Sessions: 3 live sessions, 1 rogue".
    pub fn count_name(&self) -> String {
        match self.rogue {
            0 => format!("Sessions: {}", self.live_words()),
            rogue => format!("Sessions: {}, {rogue} rogue", self.live_words()),
        }
    }
}

/// A colour of a screen as `prw` words it: `"text"`, `"ground"`, `{"ansi": 2}` or `{"rgb": [1, 2, 3]}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScreenHue {
    Text,
    Ground,
    Ansi(u8),
    Rgb(u8, u8, u8),
}

impl From<ScreenHue> for TermHue {
    fn from(hue: ScreenHue) -> TermHue {
        match hue {
            ScreenHue::Text => TermHue::Text,
            ScreenHue::Ground => TermHue::Ground,
            ScreenHue::Ansi(n) => TermHue::Ansi(n),
            ScreenHue::Rgb(r, g, b) => TermHue::Rgb(r, g, b),
        }
    }
}

/// A stretch of a row that looks the same all through.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ScreenRun {
    pub text: String,
    pub fg: ScreenHue,
    pub bg: ScreenHue,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub dim: bool,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub under: bool,
}

/// A session's screen: the host's while it runs, else the last one it kept.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Screen {
    pub live: bool,
    /// When the session ended, as `prw` says it; empty while it lives.
    pub ended: String,
    pub rows: Vec<Vec<ScreenRun>>,
}

impl Screen {
    pub fn parse(body: &str) -> Result<Screen, serde_json::Error> {
        serde_json::from_str(body)
    }
}

/// The size of a session's terminal, in columns and rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct ScreenSize {
    pub cols: u16,
    pub rows: u16,
}

impl ScreenSize {
    /// The size a session had before it was sized, from the body of `POST /api/sessions/size`: `{"ok": true, "was": {..}}`.
    pub fn parse_was(body: &str) -> Result<ScreenSize, serde_json::Error> {
        #[derive(Deserialize)]
        struct Sized {
            was: ScreenSize,
        }
        serde_json::from_str::<Sized>(body).map(|sized| sized.was)
    }
}

type Reading<T> = Receiver<Result<T, String>>;

/// A session's screen open in its dialog: the last screen read, why a read failed, and the one read in flight. A live
/// screen is read again every `SCREEN_EVERY` seconds; an ended one was read once. Closing it drops the read.
pub struct ScreenView {
    pub id: String,
    pub name: String,
    pub screen: Option<Screen>,
    pub failed: Option<String>,
    reading: Option<Reading<Screen>>,
    next: f64,
    /// The columns and rows the dialog has room for, as it last drew.
    fit: Option<ScreenSize>,
    /// The size last asked of the session, and the one it had before the first ask.
    sized: Option<ScreenSize>,
    was: Option<ScreenSize>,
    sizing: Option<Reading<ScreenSize>>,
}

impl ScreenView {
    /// Opens the screen of session `id` and reads it at once.
    pub fn open(prw: &dyn Prw, id: String, name: String) -> ScreenView {
        let reading = Some(prw.session_screen(id.clone()));
        ScreenView {
            id,
            name,
            screen: None,
            failed: None,
            reading,
            next: 0.0,
            fit: None,
            sized: None,
            was: None,
            sizing: None,
        }
    }

    /// The dialog has room for `cols` x `rows`: a live session is sized to it at the next poll, once for each size.
    pub fn fit(&mut self, cols: u16, rows: u16) {
        self.fit = Some(ScreenSize { cols, rows });
    }

    /// Gives the session the size it had before the dialog sized it. Nothing when it was never sized.
    pub fn restore(&self, prw: &dyn Prw) {
        if let Some(was) = self.was {
            prw.session_size(self.id.clone(), was.cols, was.rows);
        }
    }

    /// Whether the screen on show is a live one.
    pub fn is_live(&self) -> bool {
        self.screen.as_ref().is_some_and(|screen| screen.live)
    }

    /// Whether it is read again by itself: a live screen, and one that has not come yet (its first read failed). An ended
    /// screen was read once.
    fn is_read_again(&self) -> bool {
        self.screen.as_ref().is_none_or(|screen| screen.live)
    }

    /// Takes the answers that have come and asks what is due: the screen again, and the dialog's size.
    pub fn poll(&mut self, prw: &dyn Prw, now: f64) {
        self.read(prw, now);
        self.size(prw, now);
    }

    /// Asks the live session for the size the dialog has room for when it changed, and keeps the size it had before the
    /// first ask. A failed ask is not repeated: the session stays at the size it has. The screen is read again at once.
    fn size(&mut self, prw: &dyn Prw, now: f64) {
        if let Some(receiver) = &self.sizing {
            match receiver.try_recv() {
                Err(TryRecvError::Empty) => return,
                Ok(Ok(was)) => {
                    self.was.get_or_insert(was);
                    self.next = now;
                }
                Ok(Err(_)) | Err(TryRecvError::Disconnected) => {}
            }
            self.sizing = None;
        }
        if let Some(fit) = self
            .fit
            .filter(|fit| self.is_live() && self.sized != Some(*fit))
        {
            self.sized = Some(fit);
            self.sizing = Some(prw.session_size(self.id.clone(), fit.cols, fit.rows));
        }
    }

    /// Takes the answer that has come: a failed read keeps the last screen. A screen read again is read when it is due.
    fn read(&mut self, prw: &dyn Prw, now: f64) {
        if let Some(receiver) = &self.reading {
            let result = match receiver.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    Err("Reading the screen ended without an answer".into())
                }
            };
            self.reading = None;
            self.next = now + SCREEN_EVERY;
            match result {
                Ok(screen) => {
                    self.failed = None;
                    self.screen = Some(screen);
                }
                Err(why) => self.failed = Some(why),
            }
        } else if self.is_read_again() && now >= self.next {
            self.reading = Some(prw.session_screen(self.id.clone()));
        }
    }

    /// Seconds until the next read is due; none for an ended screen and while a read runs.
    pub fn next_wait(&self, now: f64) -> Option<f64> {
        (self.reading.is_none() && self.is_read_again()).then(|| (self.next - now).max(0.0))
    }
}

/// What the window keeps of Sessions: the last answer and why a read failed, the page asked, the one read in flight, and the
/// screen open in its dialog. Nothing here is saved.
pub struct SessionsState {
    pub answer: Option<SessionsAnswer>,
    pub failed: Option<String>,
    /// The page asked, counted from 1.
    pub page: usize,
    pub screen: Option<ScreenView>,
    reading: Option<Reading<SessionsAnswer>>,
    /// A read asked for while another ran: it goes out when that one is in, asking the page picked meanwhile.
    again: bool,
    /// When the next read is due while the pane shows, on egui's clock.
    next: f64,
}

impl Default for SessionsState {
    fn default() -> Self {
        SessionsState {
            answer: None,
            failed: None,
            page: 1,
            screen: None,
            reading: None,
            again: false,
            next: 0.0,
        }
    }
}

impl SessionsState {
    /// Whether a read of the list is in flight.
    pub fn is_listing(&self) -> bool {
        self.reading.is_some()
    }

    fn ask(&mut self, prw: &dyn Prw) {
        if self.reading.is_none() {
            self.again = false;
            self.reading = Some(prw.sessions(self.page));
        }
    }

    /// The round that reads My PRs reads the sessions with it, as the status bar counts them. Nothing while a read runs.
    pub fn read_round(&mut self, prw: &dyn Prw) {
        self.ask(prw);
    }

    /// The refresh icon: reads the page again. While a read runs, it reads once that one is in.
    pub fn refresh(&mut self, prw: &dyn Prw) {
        self.again = true;
        self.ask(prw);
    }

    /// A page picked, counted from 1.
    pub fn pick_page(&mut self, prw: &dyn Prw, page: usize) {
        self.page = page.max(1);
        self.refresh(prw);
    }

    /// Opens the screen of the session `id`, named `name`, in its dialog.
    pub fn open(&mut self, prw: &dyn Prw, id: String, name: String) {
        self.close_screen(prw);
        self.screen = Some(ScreenView::open(prw, id, name));
    }

    /// Closes the dialog: what was in flight for it is dropped, and its session gets its own size back.
    pub fn close_screen(&mut self, prw: &dyn Prw) {
        if let Some(view) = self.screen.take() {
            view.restore(prw);
        }
    }

    /// Takes the answer that has come. A failed read keeps the last rows. The page `prw` answered stays the page asked,
    /// unless another read waits: `prw` clamps a page past the last, and a later pick must not be undone by an older answer.
    /// While the pane shows (`shown`) it reads every `SESSIONS_EVERY` seconds.
    pub fn poll(&mut self, prw: &dyn Prw, now: f64, shown: bool) -> bool {
        let mut landed = false;
        if let Some(receiver) = &self.reading {
            let result = match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    Some(Err("Reading Sessions ended without an answer".into()))
                }
            };
            if let Some(result) = result {
                self.reading = None;
                self.next = now + SESSIONS_EVERY;
                match result {
                    Ok(answer) => {
                        landed = true;
                        self.failed = None;
                        if !self.again {
                            self.page = answer.page.max(1);
                        }
                        self.answer = Some(answer);
                    }
                    Err(why) => self.failed = Some(why),
                }
            }
        }
        if self.again || (shown && now >= self.next) {
            self.ask(prw);
        }
        if let Some(view) = &mut self.screen {
            view.poll(prw, now);
        }
        landed && self.reading.is_none()
    }

    /// Seconds until something is due by itself: the pane's next read while it shows, and a live screen's.
    pub fn next_wait(&self, now: f64, shown: bool) -> Option<f64> {
        let pane = (shown && self.reading.is_none()).then(|| (self.next - now).max(0.0));
        let screen = self.screen.as_ref().and_then(|view| view.next_wait(now));
        match (pane, screen) {
            (Some(pane), Some(screen)) => Some(pane.min(screen)),
            (one, other) => one.or(other),
        }
    }
}

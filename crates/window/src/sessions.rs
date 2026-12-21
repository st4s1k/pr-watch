use crate::ask::Ask;
use crate::myprs::FoldPress;
use crate::prw::{CardAction, Prw};
use crate::reading::Reading as PollReading;
use crate::sessionrow::Slots;
use crate::sessionspane::SessionsGo;
use eframe::egui::Ui;
pub use prw_answers::mineparts::Watch;
pub use prw_answers::sessions::{
    RunStyle, Screen, ScreenHue, ScreenRun, ScreenSize, SessionRow, SessionsAnswer,
};
use prw_ui::theme::{TermHue, Tone};
use std::sync::mpsc::Receiver;

pub const SESSIONS_EVERY: f64 = 5.0;

pub const SESSIONS_CLOSED_EVERY: f64 = 30.0;

pub const SCREEN_EVERY: f64 = 2.0;

pub trait SessionRowUi {
    fn tone(&self) -> Tone;
    fn action(&self, press: &FoldPress) -> CardAction;
}

impl SessionRowUi for SessionRow {
    fn tone(&self) -> Tone {
        match &*self.tone {
            "red" => Tone::Red,
            "grey" => Tone::Muted,
            "blue" => Tone::Blue,
            "green" => Tone::Green,
            _ => Tone::Plain,
        }
    }

    fn action(&self, press: &FoldPress) -> CardAction {
        CardAction::Session {
            id: self.id.clone(),
            repo: self.repo.clone(),
            pr: self.pr,
            key: self.key.clone(),
            word: press.word.clone(),
        }
    }
}

pub trait ScreenHueUi {
    fn term_hue(self) -> TermHue;
}

impl ScreenHueUi for ScreenHue {
    fn term_hue(self) -> TermHue {
        match self {
            ScreenHue::Text => TermHue::Text,
            ScreenHue::Ground => TermHue::Ground,
            ScreenHue::Ansi(n) => TermHue::Ansi(n),
            ScreenHue::Rgb(r, g, b) => TermHue::Rgb(r, g, b),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Off,
    Asking { fresh: bool },
    On,
}

pub struct ScreenView {
    pub id: String,
    pub name: String,
    pub screen: Option<Screen>,
    pub failed: Option<String>,
    pub own_size: bool,
    pub input: Input,
    pub unsent: Option<String>,
    pub placed: bool,
    pub scrolled_up: Option<f32>,
    pub dropped: usize,
    waiting: bool,
    keys: String,
    typing: Option<Receiver<Result<String, String>>>,
    reading: Option<Receiver<Result<Screen, String>>>,
    next: f64,
    fit: Option<ScreenSize>,
    sized: Option<ScreenSize>,
    was: Option<ScreenSize>,
    sizing: Option<Receiver<Result<ScreenSize, String>>>,
}

impl ScreenView {
    pub fn open(id: String, name: String) -> ScreenView {
        ScreenView {
            id,
            name,
            screen: None,
            failed: None,
            own_size: false,
            input: Input::Off,
            unsent: None,
            placed: false,
            scrolled_up: None,
            dropped: 0,
            waiting: true,
            keys: String::new(),
            typing: None,
            reading: None,
            next: 0.0,
            fit: None,
            sized: None,
            was: None,
            sizing: None,
        }
    }

    pub fn fit(&mut self, cols: u16, rows: u16) {
        self.fit = Some(ScreenSize { cols, rows });
    }

    pub fn restore(&self, prw: &dyn Prw) {
        if let Some(was) = self.was {
            prw.session_size(self.id.clone(), was.cols, was.rows);
        }
    }

    pub fn is_live(&self) -> bool {
        self.screen.as_ref().is_some_and(|screen| screen.live)
    }

    fn cursor(&self) -> String {
        self.screen
            .as_ref()
            .map(|screen| screen.cursor.clone())
            .unwrap_or_default()
    }

    pub fn is_sizing(&self) -> bool {
        self.waiting
    }

    fn is_read_again(&self) -> bool {
        self.screen.as_ref().is_none_or(|screen| screen.live)
    }

    pub fn poll(&mut self, prw: &dyn Prw, now: f64) {
        self.size(prw, now);
        self.read(prw, now);
        self.typed(prw, now);
    }

    pub fn type_in(&mut self, prw: &dyn Prw, keys: &str) {
        if self.input == Input::On {
            self.keys.push_str(keys);
            self.send(prw);
        }
    }

    fn typed(&mut self, prw: &dyn Prw, now: f64) {
        if let Some(receiver) = &self.typing {
            let Some(outcome) = PollReading::<()>::recv_raw(receiver) else {
                return;
            };
            match outcome {
                Some(Ok(_)) => {
                    self.unsent = None;
                    self.next = now;
                }
                Some(Err(why)) => self.unsent = Some(why),
                None => self.unsent = Some("The keys got no answer".into()),
            }
            self.typing = None;
        }
        self.send(prw);
    }

    fn send(&mut self, prw: &dyn Prw) {
        if self.typing.is_none() && !self.keys.is_empty() {
            let keys = std::mem::take(&mut self.keys);
            self.typing = Some(prw.session_keys(self.id.clone(), keys));
        }
    }

    fn size(&mut self, prw: &dyn Prw, now: f64) {
        if let Some(receiver) = &self.sizing {
            let Some(outcome) = PollReading::<ScreenSize>::recv_raw(receiver) else {
                return;
            };
            match outcome {
                Some(Ok(was)) => {
                    self.was.get_or_insert(was);
                    self.own_size = false;
                }
                Some(Err(_)) | None => self.own_size = true,
            }
            self.next = now;
            self.sizing = None;
        }
        if let Some(fit) = self
            .fit
            .filter(|fit| self.is_read_again() && self.sized != Some(*fit))
        {
            self.sized = Some(fit);
            self.waiting = true;
            self.reading = None;
            self.sizing = Some(prw.session_size(self.id.clone(), fit.cols, fit.rows));
        }
    }

    fn read(&mut self, prw: &dyn Prw, now: f64) {
        if let Some(receiver) = &self.reading {
            let Some(result) = PollReading::recv(receiver, "Reading the screen") else {
                return;
            };
            self.reading = None;
            self.next = now + SCREEN_EVERY;
            self.waiting = false;
            match result {
                Ok(mut screen) => {
                    self.failed = None;
                    if let Some(old) = self.screen.take() {
                        self.dropped += screen.follow(old);
                    }
                    self.screen = Some(screen);
                }
                Err(why) => self.failed = Some(why),
            }
        } else if self.is_due() && now >= self.next {
            self.reading = Some(prw.session_screen(self.id.clone(), self.cursor()));
        }
    }

    fn is_due(&self) -> bool {
        self.fit.is_some() && self.sizing.is_none() && self.is_read_again()
    }

    pub fn next_wait(&self, now: f64) -> Option<f64> {
        (self.reading.is_none() && self.sizing.is_none() && self.is_read_again())
            .then(|| (self.next - now).max(0.0))
    }
}

struct CachedSlots {
    now: i64,
    scale: u32,
    slots: Slots,
}

pub struct SessionsState {
    pub page: usize,
    pub screen: Option<ScreenView>,
    reading: PollReading<SessionsAnswer>,
    ended: Option<f64>,
    slots: Option<CachedSlots>,
}

impl Default for SessionsState {
    fn default() -> Self {
        SessionsState {
            page: 1,
            screen: None,
            reading: PollReading::default(),
            ended: None,
            slots: None,
        }
    }
}

impl SessionsState {
    pub fn answer(&self) -> Option<&SessionsAnswer> {
        self.reading.answer()
    }

    pub fn failed(&self) -> Option<&str> {
        self.reading.failed()
    }

    pub fn set_answer(&mut self, answer: Option<SessionsAnswer>) {
        self.reading.set_answer(answer);
        self.slots = None;
    }

    pub fn slots_for(&mut self, ui: &Ui, now: i64) -> Option<(&SessionsAnswer, &Slots)> {
        let answer = self.reading.answer()?;
        let scale = ui.ctx().pixels_per_point().to_bits();
        let fresh = self
            .slots
            .as_ref()
            .is_some_and(|cached| cached.now == now && cached.scale == scale);
        if !fresh {
            let slots = Slots::of(ui, &answer.rows, now);
            self.slots = Some(CachedSlots { now, scale, slots });
        }
        Some((answer, &self.slots.as_ref()?.slots))
    }

    pub fn is_listing(&self) -> bool {
        self.reading.is_reading()
    }

    fn ask(&mut self, prw: &dyn Prw) {
        if !self.reading.is_reading() {
            self.reading
                .replace_as("Reading Sessions", prw.sessions(self.page));
        }
    }

    pub fn refresh(&mut self, prw: &dyn Prw) {
        self.reading.mark_again();
        self.ask(prw);
    }

    pub fn pick_page(&mut self, prw: &dyn Prw, page: usize) {
        self.page = page.max(1);
        self.refresh(prw);
    }

    pub fn open(&mut self, prw: &dyn Prw, id: String, name: String) {
        self.close_screen(prw);
        self.screen = Some(ScreenView::open(id, name));
    }

    pub fn close_screen(&mut self, prw: &dyn Prw) {
        if let Some(view) = self.screen.take() {
            view.restore(prw);
        }
    }

    pub fn poll(&mut self, prw: &dyn Prw, now: f64, shown: bool) -> bool {
        let was_reading = self.reading.is_reading();
        let again = self.reading.has_again();
        let landed = if let Some(answer) = self.reading.poll_once() {
            if !again {
                self.page = answer.page.max(1);
            }
            self.slots = None;
            true
        } else {
            false
        };
        if was_reading && !self.reading.is_reading() {
            self.ended = Some(now);
        }
        if self.reading.has_again() || (!self.reading.is_reading() && now >= self.due(shown)) {
            self.ask(prw);
        }
        if let Some(view) = &mut self.screen {
            view.poll(prw, now);
        }
        landed && !self.reading.is_reading()
    }

    fn due(&self, shown: bool) -> f64 {
        let every = if shown {
            SESSIONS_EVERY
        } else {
            SESSIONS_CLOSED_EVERY
        };
        self.ended.map_or(f64::NEG_INFINITY, |ended| ended + every)
    }

    pub fn next_wait(&self, now: f64, shown: bool) -> Option<f64> {
        let pane = (!self.reading.is_reading()).then(|| (self.due(shown) - now).max(0.0));
        let screen = self.screen.as_ref().and_then(|view| view.next_wait(now));
        match (pane, screen) {
            (Some(pane), Some(screen)) => Some(pane.min(screen)),
            (one, other) => one.or(other),
        }
    }

    pub fn go(&mut self, go: SessionsGo, prw: &dyn Prw) -> Option<SessionsOut> {
        match go {
            SessionsGo::Refresh => {
                self.refresh(prw);
                None
            }
            SessionsGo::Page(page) => {
                self.pick_page(prw, page);
                None
            }
            SessionsGo::Open { id, name } => {
                self.open(prw, id, name);
                None
            }
            SessionsGo::Press(action) => Some(SessionsOut::Press(action)),
            SessionsGo::Ask(ask) => Some(SessionsOut::Ask(ask)),
        }
    }
}

pub enum SessionsOut {
    Press(CardAction),
    Ask(Ask),
}

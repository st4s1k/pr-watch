// What the window keeps of the menu-bar panel: the last `/api/panel` answer, the read in flight, which tile is picked, the
// question that stands (Shut down, Quit) and the press in flight. Nothing here is saved. The icon reads the same answer, so one
// read feeds both: every few seconds while the panel is shut, every two while it is open.
use crate::menuicon::{IconLook, Ink};
use crate::pane::Pane;
use crate::panel::{PanelAnswer, PanelPress};
use crate::prw::Prw;
use crate::tray::TrayShown;
use std::sync::mpsc::{Receiver, TryRecvError};

/// How often the answer is read while the panel is open, and while only the icon shows it, in seconds.
const OPEN_EVERY: f64 = 2.0;
const SHUT_EVERY: f64 = 10.0;

/// The question that stands over the tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelAsk {
    Shutdown,
    Quit,
}

impl PanelAsk {
    /// The question's title and the line under it, as the panel and the top bar both say them.
    pub fn words(self, answer: &PanelAnswer) -> (String, String) {
        let running = !answer.running.is_empty();
        let them = answer.them();
        let names = answer.running.join(", ");
        match (self, running) {
            (PanelAsk::Shutdown, false) => (
                "Shut down PR Watch?".to_string(),
                "Nothing is checked, reviewed or updated until you power it on.".to_string(),
            ),
            (PanelAsk::Shutdown, true) => (
                "Shut down PR Watch?".to_string(),
                format!("{names}: a review runs. Let {them} finish, or stop {them} now."),
            ),
            (PanelAsk::Quit, _) => (
                "Quit PR Watch?".to_string(),
                format!("A review runs ({names}). Quitting stops {them}."),
            ),
        }
    }

    /// The answers it offers, each with its words, what it presses and whether it is a red one; Cancel is the last.
    pub fn choices(self, answer: &PanelAnswer) -> Vec<(String, PanelGo, bool)> {
        let them = answer.them();
        let cancel = ("Cancel".to_string(), PanelGo::Cancel, false);
        match (self, !answer.running.is_empty()) {
            (PanelAsk::Shutdown, true) => vec![
                (
                    format!("Shut down, let {them} finish"),
                    PanelGo::Sure {
                        review: Some("finish".into()),
                    },
                    true,
                ),
                (
                    format!("Shut down and stop {them}"),
                    PanelGo::Sure {
                        review: Some("stop".into()),
                    },
                    true,
                ),
                cancel,
            ],
            (PanelAsk::Shutdown, false) => vec![
                ("Shut down".into(), PanelGo::Sure { review: None }, true),
                cancel,
            ],
            (PanelAsk::Quit, _) => vec![
                ("Quit".into(), PanelGo::Sure { review: None }, true),
                cancel,
            ],
        }
    }
}

/// What a press of the panel asks. Most of it is the panel's own, and a few are for the window to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PanelGo {
    /// A tile: the list under it shows.
    Pick(String),
    CheckNow,
    /// The power button: Power on, or the question before Shut down.
    Power,
    /// A choice of the check interval.
    Every(i64),
    /// OK on the pause note: it has been read.
    NoteSeen,
    /// Back to the interval the pause had: the note goes once it is set.
    Back(i64),
    /// Run it from here, on the banner: the watcher of another copy comes to this one.
    Take,
    Switch {
        id: String,
        on: bool,
    },
    /// A row: the PR opens on GitHub.
    Url(String),
    /// A "+3 more" or a menu row: the pane opens in the window.
    Pane(Pane),
    /// The new release's Update: the window's Update available dialog opens.
    Update,
    /// Quit, which asks first while a review runs.
    Quit,
    /// The yes of the question that stands; `review` is what a review that runs does when Shut down is asked.
    Sure {
        review: Option<String>,
    },
    Cancel,
}

/// What the window does for the panel, once the panel has done its part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outside {
    CheckNow,
    Url(String),
    Pane(Pane),
    Update,
    Quit,
}

/// The panel's state.
pub struct PanelState {
    pub answer: Option<PanelAnswer>,
    /// Why the last press failed, in red under the first line.
    pub failed: Option<String>,
    /// Why the last read failed: the icon greys and says it, and the panel keeps the last answer.
    pub lost: Option<String>,
    /// The panel is open: it reads faster.
    pub open: bool,
    /// The tile picked: `me`, `reviewing`, `queued` or `mine`.
    pub pick: String,
    pub asking: Option<PanelAsk>,
    reading: Option<Receiver<Result<PanelAnswer, String>>>,
    pressing: Vec<Receiver<Result<String, String>>>,
    /// Egui time of the next read.
    next: f64,
}

impl Default for PanelState {
    fn default() -> Self {
        PanelState {
            answer: None,
            failed: None,
            lost: None,
            open: false,
            pick: "me".into(),
            asking: None,
            reading: None,
            pressing: Vec::new(),
            next: 0.0,
        }
    }
}

impl PanelState {
    /// The panel opens: it reads at once, and starts on Your turn.
    pub fn open(&mut self) {
        self.open = true;
        self.next = 0.0;
    }

    /// The panel shuts: a question that stood is let go.
    pub fn close(&mut self) {
        self.open = false;
        self.asking = None;
    }

    /// Takes the answers that have come, and reads again when it is time.
    pub fn poll(&mut self, prw: &dyn Prw, now: f64) {
        if let Some(receiver) = &self.reading {
            let result = match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    Some(Err("Reading the panel ended without an answer".into()))
                }
            };
            if let Some(result) = result {
                self.reading = None;
                match result {
                    Ok(answer) => {
                        self.lost = None;
                        self.answer = Some(answer);
                    }
                    Err(why) => self.lost = Some(why),
                }
            }
        }
        let pressed = self.pressing.len();
        self.pressing
            .retain_mut(|receiver| match receiver.try_recv() {
                Ok(Ok(_)) => false,
                Ok(Err(why)) => {
                    self.failed = Some(why);
                    false
                }
                Err(TryRecvError::Empty) => true,
                Err(TryRecvError::Disconnected) => false,
            });
        if pressed > self.pressing.len() {
            self.next = 0.0; // a press was answered: read what it changed
        }
        if self.reading.is_none() && now >= self.next {
            self.reading = Some(prw.panel());
            self.next = now + if self.open { OPEN_EVERY } else { SHUT_EVERY };
        }
    }

    /// Whether a read or a press is in flight.
    pub fn is_busy(&self) -> bool {
        self.reading.is_some() || !self.pressing.is_empty()
    }

    /// Seconds until the next read is due, none while one runs.
    pub fn next_wait(&self, now: f64) -> Option<f64> {
        self.reading.is_none().then(|| (self.next - now).max(0.0))
    }

    /// What the menu-bar icon shows: what `prw` says, or a grey icon that says why it cannot (as the Swift icon did while the
    /// dashboard did not answer).
    pub fn shown(&self, ink: Ink) -> TrayShown {
        match (&self.answer, &self.lost) {
            (Some(answer), None) => TrayShown {
                look: answer.look,
                ink,
                count: answer.count,
                tip: answer.tip.clone(),
            },
            (_, lost) => TrayShown {
                look: IconLook {
                    grey: true,
                    ..IconLook::default()
                },
                ink,
                count: 0,
                tip: format!("PR Watch: {}", lost.as_deref().unwrap_or("Starting…")),
            },
        }
    }

    /// Does what the panel asked. What is the window's to do comes back.
    pub fn go(&mut self, go: PanelGo, prw: &dyn Prw) -> Option<Outside> {
        match go {
            PanelGo::Pick(id) => self.pick = id,
            PanelGo::CheckNow => return Some(Outside::CheckNow),
            PanelGo::Power if self.answer.is_none() => {} // nothing known yet: not off, not on
            PanelGo::Power => {
                if self.answer.as_ref().is_some_and(|answer| answer.off) {
                    self.press(PanelPress::PowerOn, prw);
                } else {
                    self.asking = Some(PanelAsk::Shutdown);
                }
            }
            PanelGo::Every(seconds) => {
                if let Some(answer) = &mut self.answer {
                    answer.interval = seconds;
                    answer.manual = seconds == 0;
                }
                self.press(PanelPress::Interval { seconds }, prw);
            }
            PanelGo::NoteSeen => {
                if let Some(answer) = &mut self.answer {
                    answer.pause_note = None;
                }
                self.press(PanelPress::PauseNoteSeen, prw);
            }
            PanelGo::Back(seconds) => {
                if let Some(answer) = &mut self.answer {
                    answer.interval = seconds;
                    answer.manual = false;
                    answer.pause_note = None;
                }
                self.press(PanelPress::Interval { seconds }, prw);
                self.press(PanelPress::PauseNoteSeen, prw);
            }
            PanelGo::Take => self.press(PanelPress::TakeWatcher, prw),
            PanelGo::Switch { id, on } => {
                if let Some(one) = self
                    .answer
                    .iter_mut()
                    .flat_map(|answer| answer.switches.iter_mut())
                    .find(|one| one.id == id)
                {
                    one.on = on; // at once; the next read says what `prw` kept
                }
                self.press(PanelPress::Switch { id, on }, prw);
            }
            PanelGo::Url(url) => return Some(Outside::Url(url)),
            PanelGo::Pane(pane) => return Some(Outside::Pane(pane)),
            PanelGo::Update => return Some(Outside::Update),
            PanelGo::Quit => {
                let running = self.answer.as_ref().is_some_and(|a| !a.running.is_empty());
                if running {
                    self.asking = Some(PanelAsk::Quit);
                } else {
                    return Some(Outside::Quit);
                }
            }
            PanelGo::Sure { review } => match self.asking.take() {
                Some(PanelAsk::Shutdown) => {
                    self.press(PanelPress::Shutdown { review }, prw);
                }
                Some(PanelAsk::Quit) => return Some(Outside::Quit),
                None => {}
            },
            PanelGo::Cancel => self.asking = None,
        }
        None
    }

    fn press(&mut self, press: PanelPress, prw: &dyn Prw) {
        self.failed = None;
        self.pressing.push(prw.panel_press(press));
    }
}

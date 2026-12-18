use crate::menuicon::{IconLook, Ink};
use crate::pane::Pane;
use crate::panel::{PanelAnswer, PanelPress};
use crate::prw::Prw;
use crate::reading::Reading;
use crate::settings::Section;
use crate::tray::TrayShown;
use crate::updateline::InstallDone;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

const OPEN_EVERY: f64 = 2.0;
const SHUT_EVERY: f64 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelAsk {
    Shutdown,
    Quit,
}

impl PanelAsk {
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PanelGo {
    Pick(String),
    CheckNow,
    Power,
    Every {
        after: bool,
        seconds: i64,
    },
    Hours {
        from: String,
        to: String,
        on: Option<bool>,
    },
    NoteSeen,
    ProviderNoteSeen,
    ProviderSettings,
    InstallPlus,
    DismissPlusMigration,
    Back(i64),
    Take,
    Switch {
        id: String,
        on: bool,
    },
    Url(String),
    Pane(Pane),
    Update,
    Quit,
    Sure {
        review: Option<String>,
    },
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outside {
    CheckNow,
    Url(String),
    Pane(Pane),
    Settings(Section),
    Update,
    Quit,
}

#[derive(Default)]
enum PlusInstall {
    #[default]
    Idle,
    Running(Receiver<Result<InstallDone, String>>),
    Failed(String),
}

pub struct PanelState {
    pub answer: Option<PanelAnswer>,
    pub failed: Option<String>,
    pub lost: Option<String>,
    pub open: bool,
    pub pick: String,
    pub asking: Option<PanelAsk>,
    reading: Option<Receiver<Result<PanelAnswer, String>>>,
    pressing: Vec<Receiver<Result<String, String>>>,
    plus_install: PlusInstall,
    switch_to: Option<PathBuf>,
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
            plus_install: PlusInstall::Idle,
            switch_to: None,
            next: 0.0,
        }
    }
}

impl PanelState {
    const TILE_ORDER: [&str; 4] = ["me", "reviewing", "queued", "mine"];

    pub fn plus_installing(&self) -> bool {
        matches!(self.plus_install, PlusInstall::Running(_))
    }

    pub fn plus_install_error(&self) -> Option<&str> {
        match &self.plus_install {
            PlusInstall::Failed(why) => Some(why),
            PlusInstall::Idle | PlusInstall::Running(_) => None,
        }
    }

    pub fn take_switch_to(&mut self) -> Option<PathBuf> {
        self.switch_to.take()
    }

    pub fn open(&mut self) {
        self.open = true;
        self.next = 0.0;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.asking = None;
    }

    #[must_use]
    pub fn shown_copy(&self) -> PanelState {
        PanelState {
            answer: self.answer.clone(),
            failed: self.failed.clone(),
            lost: self.lost.clone(),
            open: self.open,
            pick: self.pick.clone(),
            asking: self.asking,
            ..PanelState::default()
        }
    }

    pub fn shows_same(&self, other: &PanelState) -> bool {
        self.answer == other.answer
            && self.failed == other.failed
            && self.lost == other.lost
            && self.pick == other.pick
            && self.asking == other.asking
    }

    pub fn sync_pick(&mut self) {
        let Some(answer) = &self.answer else {
            return;
        };
        let active_has_items = answer
            .tiles
            .iter()
            .any(|tile| tile.id == self.pick && tile.count > 0);
        if active_has_items {
            return;
        }
        if let Some(id) = Self::TILE_ORDER.into_iter().find(|id| {
            answer
                .tiles
                .iter()
                .any(|tile| tile.id == *id && tile.count > 0)
        }) {
            self.pick = id.into();
        }
    }

    pub fn poll(&mut self, prw: &dyn Prw, now: f64) {
        if let Some(receiver) = &self.reading {
            if let Some(result) = Reading::recv(receiver, "Reading the panel") {
                self.reading = None;
                match result {
                    Ok(answer) => {
                        self.lost = None;
                        self.answer = Some(answer);
                        self.sync_pick();
                    }
                    Err(why) => self.lost = Some(why),
                }
            }
        }
        let pressed = self.pressing.len();
        self.pressing.retain_mut(|receiver| {
            match Reading::<Result<String, String>>::recv_raw(receiver) {
                Some(Some(Ok(_)) | None) => false,
                Some(Some(Err(why))) => {
                    self.failed = Some(why);
                    false
                }
                None => true,
            }
        });
        if pressed > self.pressing.len() {
            self.next = 0.0;
        }
        if let PlusInstall::Running(receiver) = &self.plus_install {
            if let Some(result) = Reading::recv(receiver, "Installing PR Watch Plus") {
                match result {
                    Ok(done) => {
                        self.plus_install = PlusInstall::Idle;
                        if let Some(app) = done.installed_app {
                            self.switch_to = Some(app);
                        }
                    }
                    Err(why) => self.plus_install = PlusInstall::Failed(why),
                }
                self.next = 0.0;
            }
        }
        if self.reading.is_none() && now >= self.next {
            self.reading = Some(prw.panel());
            self.next = now + if self.open { OPEN_EVERY } else { SHUT_EVERY };
        }
    }

    pub fn next_wait(&self, now: f64) -> Option<f64> {
        self.reading.is_none().then(|| (self.next - now).max(0.0))
    }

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

    pub fn go(&mut self, go: PanelGo, prw: &dyn Prw) -> Option<Outside> {
        match go {
            PanelGo::Pick(id) => self.pick = id,
            PanelGo::CheckNow => return Some(Outside::CheckNow),
            PanelGo::Power if self.answer.is_none() => {}
            PanelGo::Power => {
                if self.answer.as_ref().is_some_and(|answer| answer.off) {
                    self.press(PanelPress::PowerOn, prw);
                } else {
                    self.asking = Some(PanelAsk::Shutdown);
                }
            }
            PanelGo::Every { after, seconds } => {
                if let Some(answer) = &mut self.answer {
                    if after {
                        answer.hours.after_every = seconds;
                        if let Some(night) = &mut answer.after_hours {
                            night.every = seconds;
                        }
                    } else {
                        answer.interval = seconds;
                        answer.manual = seconds == 0;
                    }
                }
                self.press(PanelPress::Interval { after, seconds }, prw);
            }
            PanelGo::Hours { from, to, on } => self.set_hours(from, to, on, prw),
            PanelGo::NoteSeen => {
                if let Some(answer) = &mut self.answer {
                    answer.pause_note = None;
                }
                self.press(PanelPress::PauseNoteSeen, prw);
            }
            PanelGo::ProviderNoteSeen => {
                if let Some(answer) = &mut self.answer {
                    answer.provider_note = None;
                }
                self.press(PanelPress::ProviderNoteSeen, prw);
            }
            PanelGo::ProviderSettings => {
                if let Some(answer) = &mut self.answer {
                    answer.provider_note = None;
                }
                self.press(PanelPress::ProviderNoteSeen, prw);
                return Some(Outside::Settings(Section::Claude));
            }
            PanelGo::InstallPlus => {
                if !self.plus_installing() {
                    self.plus_install = PlusInstall::Running(prw.install_plus());
                }
            }
            PanelGo::DismissPlusMigration => {
                if !self.plus_installing() {
                    self.plus_install = PlusInstall::Idle;
                    if let Some(answer) = &mut self.answer {
                        answer.plus_migration = None;
                    }
                    self.press(PanelPress::DismissPlusMigration, prw);
                }
            }
            PanelGo::Back(seconds) => {
                if let Some(answer) = &mut self.answer {
                    answer.interval = seconds;
                    answer.manual = false;
                    answer.pause_note = None;
                }
                self.press(
                    PanelPress::Interval {
                        after: false,
                        seconds,
                    },
                    prw,
                );
                self.press(PanelPress::PauseNoteSeen, prw);
            }
            PanelGo::Take => self.press(PanelPress::TakeWatcher, prw),
            PanelGo::Switch { id, on } => self.set_switch(id, on, prw),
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

    fn set_hours(&mut self, from: String, to: String, on: Option<bool>, prw: &dyn Prw) {
        if let Some(answer) = &mut self.answer {
            if let Some(on) = on {
                answer.hours.on = on;
                if !on {
                    answer.after_hours = None;
                }
            }
            if !from.is_empty() {
                answer.hours.from.clone_from(&from);
            }
            if !to.is_empty() {
                answer.hours.to.clone_from(&to);
            }
            let label = answer.hours.switch_label();
            let hours_on = answer.hours.on;
            if let Some(one) = answer
                .switches
                .iter_mut()
                .find(|one| one.id == "working-hours")
            {
                one.on = hours_on;
                one.name = label;
            }
        }
        self.press(PanelPress::Hours { from, to, on }, prw);
    }

    fn set_switch(&mut self, id: String, on: bool, prw: &dyn Prw) {
        if id == "working-hours" {
            let (from, to) = self
                .answer
                .as_ref()
                .map(|answer| (answer.hours.from.clone(), answer.hours.to.clone()))
                .unwrap_or_default();
            self.set_hours(from, to, Some(on), prw);
            return;
        }
        if let Some(one) = self
            .answer
            .iter_mut()
            .flat_map(|answer| answer.switches.iter_mut())
            .find(|one| one.id == id)
        {
            one.on = on;
        }
        self.press(PanelPress::Switch { id, on }, prw);
    }

    fn press(&mut self, press: PanelPress, prw: &dyn Prw) {
        self.failed = None;
        self.pressing.push(prw.panel_press(press));
    }
}

// The Welcome tab: the wire type of `GET /api/welcome` (what PR Watch lacks, one row each, as `prw` finds it), the state
// that reads it and says when the tab opens or closes, and the pane that draws the rows. The window checks nothing itself.
use crate::prw::Prw;
use crate::settings::Section;
use eframe::egui::{Frame, OpenUrl, RichText, ScrollArea, Ui};
use prw_ui::{theme, widgets};
use serde::Deserialize;
use std::sync::mpsc::{Receiver, TryRecvError};

/// The whole `GET /api/welcome` answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Welcome {
    pub rows: Vec<MissingRow>,
}

impl Welcome {
    pub fn parse(body: &str) -> Result<Welcome, serde_json::Error> {
        serde_json::from_str(body)
    }
}

/// One thing that is missing: a title and what to do, then the fix as a button, a download link, or a line that says
/// why it waits (`after`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct MissingRow {
    pub key: String,
    pub title: String,
    pub say: String,
    pub button: String,
    pub link: String,
    pub after: String,
}

/// Where a row's button leads inside the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Go {
    /// Open Settings on a section.
    Settings(Section),
    /// Open the Add repo dialog.
    AddRepo,
}

impl MissingRow {
    /// Where the button leads; none for a row whose fix is a download page (`link`).
    pub fn go(&self) -> Option<Go> {
        [
            ("login", Go::Settings(Section::Github)),
            ("jira", Go::Settings(Section::Jira)),
            ("repo", Go::AddRepo),
        ]
        .into_iter()
        .find(|(key, _)| *key == self.key)
        .map(|(_, go)| go)
    }
}

/// What the tab does after an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Open,
    Close,
    Keep,
}

/// What the window keeps of the Welcome tab: the last answer, why a read failed, and the one read in flight.
#[derive(Default)]
pub struct WelcomeState {
    pub answer: Option<Welcome>,
    pub failed: Option<String>,
    reading: Option<Receiver<Result<Welcome, String>>>,
    answered_once: bool,
    had_rows: bool,
}

impl WelcomeState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads `/api/welcome`. One at a time: a second ask while one runs does nothing.
    pub fn read(&mut self, prw: &dyn Prw) {
        if self.reading.is_none() {
            self.reading = Some(prw.welcome());
        }
    }

    /// Reads for a tab the person asked for (Help › Welcome): it stays, whatever the answer says.
    pub fn read_by_hand(&mut self, prw: &dyn Prw) {
        self.answered_once = true;
        self.had_rows = false;
        self.read(prw);
    }

    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    /// True until the first answer has come: a failed read is asked again, with the tab shut.
    pub fn awaits_first_answer(&self) -> bool {
        !self.answered_once
    }

    /// Takes the answer when it has come. The tab opens on the first answer with rows and is removed on the first with
    /// none, even from a kept layout; later it closes only when the rows go from some to none, so a tab opened by hand
    /// on a computer that lacks nothing stays.
    pub fn poll(&mut self) -> Shown {
        let Some(receiver) = &self.reading else {
            return Shown::Keep;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return Shown::Keep,
            Err(TryRecvError::Disconnected) => {
                Err("Reading Welcome ended without an answer".into())
            }
        };
        self.reading = None;
        let answer = match result {
            Ok(answer) => answer,
            Err(why) => {
                self.failed = Some(why);
                return Shown::Keep;
            }
        };
        self.failed = None;
        let has_rows = !answer.rows.is_empty();
        let first = !std::mem::replace(&mut self.answered_once, true);
        let emptied = std::mem::replace(&mut self.had_rows, has_rows) && !has_rows;
        self.answer = Some(answer);
        match (first, has_rows, emptied) {
            (true, true, _) => Shown::Open,
            (true, false, _) | (false, _, true) => Shown::Close,
            _ => Shown::Keep,
        }
    }
}

/// The Welcome pane drawn over `WelcomeState`.
pub struct WelcomePane<'a> {
    pub state: &'a WelcomeState,
}

impl WelcomePane<'_> {
    /// The pane; the press of a row's button, when there was one this frame.
    pub fn ui(&self, ui: &mut Ui) -> Option<Go> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let mut pressed = None;
        Frame::new()
            .fill(t.bg)
            .inner_margin(theme::KIT_MARGIN)
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("welcome_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("Welcome to PR Watch")
                                .font(theme::semibold(theme::TITLE))
                                .color(t.text),
                        );
                        ui.add_space(theme::ROW_GAP);
                        if let Some(why) = &self.state.failed {
                            ui.label(RichText::new(why).color(t.red));
                        }
                        let Some(answer) = &self.state.answer else {
                            ui.label(RichText::new("Looking at what is missing…").color(t.muted));
                            return;
                        };
                        if answer.rows.is_empty() {
                            ui.label(RichText::new("Nothing is missing.").color(t.muted));
                            return;
                        }
                        ui.label(RichText::new("Each row says what to do.").color(t.muted));
                        for row in &answer.rows {
                            ui.add_space(theme::KIT_SECTION_GAP);
                            if let Some(go) = Self::row(ui, row) {
                                pressed = Some(go);
                            }
                        }
                    });
            });
        pressed
    }

    /// One row: its title, what to do, then its fix.
    fn row(ui: &mut Ui, row: &MissingRow) -> Option<Go> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        ui.label(
            RichText::new(&row.title)
                .font(theme::semibold(theme::BODY))
                .color(t.text),
        );
        ui.label(RichText::new(&row.say).color(t.muted));
        ui.add_space(theme::ROW_GAP);
        if !row.after.is_empty() {
            ui.label(RichText::new(&row.after).color(t.muted));
            return None;
        }
        match row.go() {
            Some(go) => widgets::link(ui, &row.button, false)
                .clicked()
                .then_some(go),
            None => {
                if !row.link.is_empty() && widgets::link(ui, &row.button, true).clicked() {
                    ui.ctx().open_url(OpenUrl::new_tab(&row.link));
                }
                None
            }
        }
    }
}

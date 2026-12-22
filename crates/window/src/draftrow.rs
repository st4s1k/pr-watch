use crate::draft::Draft;
use crate::draftstate::DraftState;
use eframe::egui::{OpenUrl, Ui};
use prw_ui::draftrow::{DraftRow as Row, DraftRowGo};
use prw_ui::widgets;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DraftGo {
    Open,
    Create { anyway: bool },
    Update,
    Discard,
    Unlink(String),
    Title(String),
    Undo(i64),
    Close,
    File(PathBuf),
}

pub struct WriteButton<'a> {
    pub draft: &'a Draft,
    pub state: &'a DraftState,
}

impl WriteButton<'_> {
    fn duplicate(&self) -> bool {
        self.state
            .said
            .as_ref()
            .is_some_and(|said| !said.duplicate.is_empty())
    }

    pub fn word(&self) -> &str {
        if self.duplicate() {
            "Create anyway"
        } else {
            &self.draft.words.press
        }
    }

    pub fn go(&self) -> DraftGo {
        match (self.duplicate(), self.draft.is_edit()) {
            (true, _) => DraftGo::Create { anyway: true },
            (false, true) => DraftGo::Update,
            (false, false) => DraftGo::Create { anyway: false },
        }
    }

    pub fn show(&self, ui: &mut Ui) -> Option<DraftGo> {
        ui.add_enabled_ui(!self.state.is_busy(), |ui| {
            widgets::main_button(ui, self.word())
        })
        .inner
        .clicked()
        .then(|| self.go())
    }
}

pub struct DraftRow<'a> {
    pub state: &'a DraftState,
    pub presses: bool,
}

impl DraftRow<'_> {
    pub fn show(&self, ui: &mut Ui) -> Option<DraftGo> {
        crate::profile_fn!();
        if let Some(said) = self.state.said.as_ref().filter(|_| self.state.is_created()) {
            let made = Row::Made {
                message: &said.message,
                link: &said.link,
            };
            if made.show(ui) == Some(DraftRowGo::Link) {
                ui.ctx().open_url(OpenUrl::new_tab(&said.link));
            }
            return None;
        }
        let draft = self.state.shown.as_ref()?;
        let write = WriteButton {
            draft,
            state: self.state,
        };
        let refusal = self
            .state
            .said
            .as_ref()
            .filter(|said| !said.ok)
            .map_or("", |said| said.message.as_str());
        let row = Row::Open {
            heading: draft.heading(),
            place: &draft.words.place,
            title: &draft.summary,
            answers: &draft.words.answers,
            needs: &draft.words.needs,
            refusal,
            press: write.word(),
            busy: self.state.is_busy(),
            presses: self.presses,
        };
        match row.show(ui)? {
            DraftRowGo::Write => Some(write.go()),
            DraftRowGo::Discard => Some(DraftGo::Discard),
            DraftRowGo::Open => Some(DraftGo::Open),
            DraftRowGo::Link => None,
        }
    }
}

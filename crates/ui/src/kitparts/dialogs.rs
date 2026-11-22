// Dialog parts of `prw-ui` for the UI kit catalog.
use crate::icons::Icon;
use crate::kit::{Fixture, Part, PartKind, PartState, PartStates, Setting, StateEntry};
use crate::question::{self, Question};
use crate::theme;
use egui::{Frame, Ui};

pub(crate) fn all() -> Vec<Box<dyn Part>> {
    vec![Box::new(QuestionPart)]
}

/// UI kit entry for `question::show` and `question::body`: the kit draws the body in a popup frame, not over the pane
pub struct QuestionPart;

impl Part for QuestionPart {
    fn id(&self) -> &'static str {
        "question"
    }

    fn title(&self) -> &'static str {
        "Question"
    }

    fn kind(&self) -> PartKind {
        PartKind::Dialog
    }

    fn note(&self) -> &'static str {
        "A press that cannot be taken back asks first: Cancel focused, the red button is the press."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["plain-button"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("title", "Stop the review?", "What is asked, in one line."),
            Setting::text("line", "Its session closes.", "What goes, in plain words."),
            Setting::text("words", "Stop", "The red button's words."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Lacks("None. Both answers are always open."),
            busy: StateEntry::Lacks("None. An answer closes the question at once."),
            error: StateEntry::Lacks(
                "None. A press that fails says why where it was pressed, not in the question.",
            ),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let title = fixture.text("title").to_string();
        let lines = [fixture.text("line").to_string()];
        let words = fixture.text("words").to_string();
        Frame::popup(ui.style()).show(ui, |ui| {
            let icon = Icon::Cross.image(theme::ICON);
            let question = Question {
                title: &title,
                lines: &lines,
                words: &words,
                icon,
            };
            let _ = question::body(ui, question, false);
        });
    }
}

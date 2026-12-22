use crate::uninstall::{Question, Removed, UninstallState};
use eframe::egui::{Context, Id, RichText, Ui};
use prw_ui::controls;
use prw_ui::dialog::Dialog;
use prw_ui::dialogfoot::{self, Foot, Press, Pressed};
use prw_ui::theme::{self, semibold};

const GOES: [&str; 4] = [
    "The watcher, the review sessions and the dashboard stop.",
    "The watcher, the skill links, the session hook and the login item are removed.",
    "Nothing else changes on GitHub: a review that runs is stopped, and its lock comes off its PR.",
    "Your ticket notes and review records stay.",
];

const UNFINISHED: &str = "Uninstall did not finish";

#[derive(PartialEq, Eq)]
enum Answer {
    Waiting,
    Close,
    Yes(bool),
}

pub struct UninstallDialog;

impl UninstallDialog {
    pub fn show(ctx: &Context, state: &mut UninstallState) -> Option<bool> {
        if state.question == Question::Closed {
            return None;
        }
        let modal = Dialog::modal(ctx, Id::unique("prw-uninstall")).show(ctx, |ui| {
            ui.set_max_width(theme::DIALOG_WIDTH);
            match &mut state.question {
                Question::Asking { keep } => Self::asking(ui, keep),
                Question::Running => {
                    ui.label(RichText::new("Uninstalling\u{2026}").font(semibold(theme::HEADING)));
                    Answer::Waiting
                }
                Question::Done(removed) => Self::done(ui, removed),
                Question::Refused(why) => Self::refused(ui, why),
                Question::Closed => Answer::Waiting,
            }
        });
        let answer = match modal.inner {
            Answer::Waiting if modal.should_close() => Answer::Close,
            answer => answer,
        };
        match answer {
            Answer::Waiting => None,
            Answer::Close => {
                state.close();
                None
            }
            Answer::Yes(keep) => Some(keep),
        }
    }

    fn asking(ui: &mut Ui, keep: &mut bool) -> Answer {
        let t = theme::tokens(ui.ctx());
        ui.label(RichText::new("Uninstall PR Watch?").font(semibold(theme::HEADING)));
        ui.add_space(theme::ROW_GAP);
        ui.label(
            RichText::new(
                "Nothing of it keeps running. A reinstall brings it back; your settings are gone for good if Keep my settings is unticked.",
            )
            .color(t.muted),
        );
        ui.add_space(theme::ROW_GAP);
        for line in GOES {
            ui.label(RichText::new(line).color(t.muted));
        }
        ui.add_space(theme::ROW_GAP);
        controls::checkbox(ui, keep, "Keep my settings").on_hover_text(
            "Your settings, your own team presets, review marks, logs and saved tokens stay, so a reinstall picks up where it left off. Unticked: those go too.",
        );
        ui.add_space(theme::SECTION_GAP);
        let foot = Foot {
            cancel: Some(Press::boxed("Cancel")),
            presses: &[Press::danger("Uninstall")],
            first: dialogfoot::newly_shown(ui, "uninstall"),
        };
        match foot.show(ui) {
            Pressed::Press(_) => Answer::Yes(*keep),
            Pressed::Cancel => Answer::Close,
            Pressed::Waiting => Answer::Waiting,
        }
    }

    fn done(ui: &mut Ui, removed: &Removed) -> Answer {
        let t = theme::tokens(ui.ctx());
        let title = if removed.unfinished() {
            UNFINISHED
        } else {
            "PR Watch is uninstalled"
        };
        ui.label(RichText::new(title).font(semibold(theme::HEADING)));
        ui.add_space(theme::ROW_GAP);
        for line in &removed.lines {
            ui.label(RichText::new(line).color(t.text));
        }
        if removed.unfinished() {
            ui.label(RichText::new("Still running:").color(t.red));
            for line in &removed.left {
                ui.label(RichText::new(line).color(t.red));
            }
        } else {
            ui.label(RichText::new("Nothing of PR Watch is left running.").color(t.muted));
        }
        Self::close(ui)
    }

    fn refused(ui: &mut Ui, why: &str) -> Answer {
        let t = theme::tokens(ui.ctx());
        ui.label(RichText::new(UNFINISHED).font(semibold(theme::HEADING)));
        ui.add_space(theme::ROW_GAP);
        ui.label(RichText::new(why).color(t.text));
        Self::close(ui)
    }

    fn close(ui: &mut Ui) -> Answer {
        ui.add_space(theme::SECTION_GAP);
        let foot = Foot {
            cancel: Some(Press::boxed("Close")),
            presses: &[],
            first: false,
        };
        match foot.show(ui) {
            Pressed::Waiting => Answer::Waiting,
            Pressed::Cancel | Pressed::Press(_) => Answer::Close,
        }
    }
}

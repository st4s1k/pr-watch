// Uninstall PR Watch, drawn: the question over the window (what goes, the Keep my settings box, Cancel and a red Uninstall), then
// the answer (what `prw` did and what still runs). Escape, a click outside and Cancel send nothing.
use crate::uninstall::{Question, Removed, UninstallState};
use eframe::egui::{Align, Context, Id, Layout, Modal, RichText, Ui};
use prw_ui::controls;
use prw_ui::question;
use prw_ui::theme::{self, semibold};
use prw_ui::widgets;

/// What the dialog's question says is going.
const GOES: [&str; 4] = [
    "The watcher, the review sessions and the dashboard stop.",
    "The watcher, the skill links, the session hook and the login item are removed.",
    "Nothing else changes on GitHub: a review that runs is stopped, and its lock comes off its PR.",
    "Your ticket notes and review records stay.",
];

/// What the person answered this frame.
#[derive(PartialEq, Eq)]
enum Answer {
    Waiting,
    Close,
    Yes(bool),
}

/// The dialog over its state.
pub struct UninstallDialog;

impl UninstallDialog {
    /// Draws the dialog while a question is open; `keep`, when the red Uninstall was pressed.
    pub fn show(ctx: &Context, state: &mut UninstallState) -> Option<bool> {
        if state.question == Question::Closed {
            return None;
        }
        let modal = Modal::new(Id::unique("prw-uninstall")).show(ctx, |ui| {
            ui.set_max_width(theme::DIALOG_WIDTH);
            match &mut state.question {
                Question::Asking { keep } => Self::asking(ui, keep),
                Question::Running => {
                    ui.label(RichText::new("Uninstalling\u{2026}").font(semibold(theme::HEADING)));
                    Answer::Waiting
                }
                Question::Done(removed) => Self::done(ui, removed),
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
            "Your settings, your own team presets, review marks and logs stay in the state folder, so a reinstall picks up where it left off. Unticked: those go too.",
        );
        ui.add_space(theme::SECTION_GAP);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let yes = widgets::stop_link(ui, "Uninstall");
            question::framed(ui);
            let cancel = ui.button("Cancel");
            match (yes.clicked(), cancel.clicked()) {
                (true, _) => Answer::Yes(*keep),
                (_, true) => Answer::Close,
                _ => Answer::Waiting,
            }
        })
        .inner
    }

    /// What `prw` did, and what still runs.
    fn done(ui: &mut Ui, removed: &Removed) -> Answer {
        let t = theme::tokens(ui.ctx());
        let title = if removed.unfinished() {
            "Uninstall did not finish"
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
        ui.add_space(theme::SECTION_GAP);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            question::framed(ui);
            if ui.button("Close").clicked() {
                Answer::Close
            } else {
                Answer::Waiting
            }
        })
        .inner
    }
}

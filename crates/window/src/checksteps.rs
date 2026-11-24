// The check's steps: what the top bar's status chip opens. The page's panel of the same name: "Last check" (or "This check" while
// one runs) with its times, one row for each step in the order the check runs them (a dot for its state, its words and its
// seconds, an amber line for what needs a look), and a foot that says when the next check is, with Check now. `prw` words all of
// it (`PanelCheck`); this draws it and gives whether Check now was pressed. A row for each repo of Read GitHub, which the page
// opens to its calls and PRs, is not here yet.
use crate::panel::{PanelCheck, PanelStep};
use eframe::egui::{Align, Layout, RichText, Ui};
use prw_ui::controls;
use prw_ui::theme::{self, Tone};

/// The steps panel.
pub struct CheckSteps<'a> {
    pub check: &'a PanelCheck,
    /// A check runs: Check now waits for it.
    pub checking: bool,
}

impl CheckSteps<'_> {
    /// The colour a state has: done is green, running blue, failed red, the rest quiet.
    fn tone(state: &str) -> Tone {
        match state {
            "done" => Tone::Green,
            "running" => Tone::Blue,
            "failed" => Tone::Red,
            _ => Tone::Muted,
        }
    }

    /// Draws the panel; gives whether Check now was pressed.
    pub fn ui(&self, ui: &mut Ui) -> bool {
        let t = theme::tokens(ui.ctx());
        ui.set_min_width(theme::DIALOG_WIDTH);
        ui.label(RichText::new("Check steps").color(t.muted));
        let head = |at: usize| self.check.head.get(at).map_or("", String::as_str);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(head(0)).font(theme::semibold(theme::BODY)));
            ui.label(RichText::new(head(1)).color(t.muted));
        });
        ui.separator();
        for step in &self.check.steps {
            Self::row(ui, step);
        }
        if !self.check.steps.is_empty() {
            ui.separator();
        }
        let mut now = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&self.check.foot).color(t.muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                now = ui
                    .add_enabled(!self.checking, eframe::egui::Button::new("Check now"))
                    .clicked();
            });
        });
        now
    }

    /// One step: its dot, its name and summary, the seconds at the right, and its lines under it.
    fn row(ui: &mut Ui, step: &PanelStep) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let tone = Self::tone(&step.state);
        ui.horizontal(|ui| {
            controls::dot(ui, tone.colour(t), step.state != "waiting");
            ui.label(RichText::new(&step.name).font(theme::semibold(theme::BODY)));
            if !step.summary.is_empty() {
                let colour = if step.state == "failed" {
                    t.red
                } else {
                    t.muted
                };
                ui.label(RichText::new(format!("· {}", step.summary)).color(colour));
            }
            if let Some(at_once) = step.at_once {
                ui.label(RichText::new(format!("· {at_once}\u{a0}at\u{a0}once")).color(t.muted));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !matches!(step.state.as_str(), "waiting" | "skipped") {
                    let seconds = (step.seconds * 10.0).round() / 10.0;
                    ui.label(RichText::new(format!("{seconds}\u{a0}s")).color(t.muted));
                }
            });
        });
        for line in &step.lines {
            let colour = if line.amber { t.amber } else { t.muted };
            ui.horizontal(|ui| {
                ui.add_space(theme::ICON);
                ui.label(RichText::new(&line.text).color(colour));
            });
        }
    }
}

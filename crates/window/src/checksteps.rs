use crate::panel::{PanelCheck, PanelSpan, PanelStep};
use eframe::egui::{self, Align, Label, Layout, Rect, RichText, Sense, Ui};
use prw_ui::controls;
use prw_ui::theme::{self, Tone};
use prw_ui::widgets;

pub struct CheckSteps<'a> {
    pub check: &'a PanelCheck,
    pub checking: bool,
}

impl CheckSteps<'_> {
    fn tone(state: &str) -> Tone {
        match state {
            "done" => Tone::Green,
            "running" => Tone::Blue,
            "failed" => Tone::Red,
            _ => Tone::Muted,
        }
    }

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
                    .add_enabled_ui(!self.checking, |ui| widgets::main_button(ui, "Check now"))
                    .inner
                    .clicked();
            });
        });
        now
    }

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
                if let Some(span) = line.bar {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        Self::timeline(ui, span, line.amber);
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            let label = ui.add(
                                Label::new(RichText::new(&line.text).color(colour)).truncate(),
                            );
                            if !line.text.is_empty() {
                                label.on_hover_text(&line.text);
                            }
                        });
                    });
                } else {
                    ui.label(RichText::new(&line.text).color(colour));
                }
            });
        }
    }

    fn timeline(ui: &mut Ui, span: PanelSpan, amber: bool) {
        let t = theme::tokens(ui.ctx());
        let size = egui::vec2(theme::TIMELINE_WIDTH, theme::STEP_BAR_HIGH);
        let (track, _) = ui.allocate_exact_size(size, Sense::hover());
        let corner = theme::STEP_BAR_CORNER;
        ui.painter().rect_filled(track, corner, t.raised);
        let x = |at: f32| track.left() + track.width() * at.clamp(0.0, 1.0);
        let right = x(span.to);
        let left = x(span.from)
            .min(right - theme::STEP_BAR_HIGH)
            .max(track.left());
        let bar = Rect::from_x_y_ranges(left..=right, track.y_range());
        let colour = if amber || span.slow { t.amber } else { t.blue };
        ui.painter().rect_filled(bar, corner, colour);
    }
}

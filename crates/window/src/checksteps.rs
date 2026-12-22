use crate::panel::{PanelAnswer, PanelCheck, PanelSpan, PanelStep};
use eframe::egui::{self, Align, Color32, Label, Layout, Rect, Response, RichText, Sense, Ui};
use prw_ui::controls;
use prw_ui::dialog::Dialog;
use prw_ui::factdot::FactDot;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme::{self, Tone};
use prw_ui::widgets;

pub struct CheckSteps<'a> {
    pub check: &'a PanelCheck,
    pub press: CheckPress,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckPress {
    Ready,
    Checking,
    Off,
}

impl CheckPress {
    pub fn of(answer: Option<&PanelAnswer>, checking: bool) -> Self {
        if answer.is_some_and(|answer| answer.off) {
            Self::Off
        } else if checking {
            Self::Checking
        } else {
            Self::Ready
        }
    }

    pub fn show(self, ui: &mut Ui, draw: impl FnOnce(&mut Ui, &str) -> Response) -> Response {
        let response = ui
            .add_enabled_ui(self == Self::Ready, |ui| draw(ui, "Check now"))
            .inner;
        match self {
            Self::Ready | Self::Checking => response,
            Self::Off => response.on_disabled_hover_text("Shut down: power on first"),
        }
    }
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
        ui.set_width(theme::DIALOG_WIDTH.min(Dialog::room(ui.ctx()).x));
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
        let right_w = SplitRow::main_button_w(ui, "Check now");
        SplitRow::wrap(right_w, theme::KIT_INLINE_WIDTH).show(
            ui,
            |ui| {
                ui.label(RichText::new(&self.check.foot).color(t.muted));
            },
            |ui| {
                now = self.press.show(ui, widgets::main_button).clicked();
            },
        );
        if now {
            ui.close();
        }
        now
    }

    fn row(ui: &mut Ui, step: &PanelStep) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let tone = Self::tone(&step.state);
        let secs = if matches!(step.state.as_str(), "waiting" | "skipped") {
            None
        } else {
            let seconds = (step.seconds * 10.0).round() / 10.0;
            Some(format!("{seconds}\u{a0}s"))
        };
        let right_w = secs.as_deref().map_or(0.0, |s| SplitRow::label_w(ui, s));
        SplitRow::wrap(right_w, theme::KIT_INLINE_WIDTH).show(
            ui,
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    controls::dot(ui, tone.colour(t), step.state != "waiting");
                    ui.spacing_mut().item_spacing.x = theme::ROW_GAP;
                    ui.label(RichText::new(&step.name).font(theme::semibold(theme::BODY)));
                    if !step.summary.is_empty() {
                        let colour = if step.state == "failed" {
                            t.red
                        } else {
                            t.muted
                        };
                        Self::fact(ui, &step.summary, colour);
                    }
                    if let Some(at_once) = step.at_once {
                        Self::fact(ui, &format!("{at_once}\u{a0}at\u{a0}once"), t.muted);
                    }
                });
            },
            |ui| {
                if let Some(secs) = &secs {
                    ui.label(RichText::new(secs).color(t.muted));
                }
            },
        );
        for line in &step.lines {
            let colour = if line.amber { t.amber } else { t.muted };
            ui.horizontal(|ui| {
                ui.add_space(theme::DOT_BOX.x + ui.spacing().item_spacing.x);
                if let Some(span) = line.bar {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        Self::timeline(ui, span, line.amber);
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(Label::new(RichText::new(&line.text).color(colour)).truncate());
                        });
                    });
                } else {
                    ui.label(RichText::new(&line.text).color(colour));
                }
            });
        }
    }

    fn fact(ui: &mut Ui, words: &str, ink: Color32) {
        FactDot::show(ui);
        ui.label(RichText::new(words).color(ink));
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

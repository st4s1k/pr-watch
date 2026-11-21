// The bottom tabs: Recent (what happened), Logs, Sessions. Each is a plain list.
use crate::data::{self, Kind};
use eframe::egui::{containers::Sides, Pos2, Rect, RichText, ScrollArea, Sense, Ui, Vec2};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Tone};
use prw_ui::widgets::{self, selectable};

/// The three plain lists under the panes
pub struct Bottom;

impl Bottom {
    fn scroll(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                content(ui);
            });
    }

    pub fn recent(ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        Self::scroll(ui, |ui| {
            for (kind, text, time) in data::RECENT {
                ui.horizontal(|ui| {
                    ui.set_height(theme::ROW + 2.0);
                    ui.add_space(theme::PAD);
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                    let (icon, colour) = match kind {
                        Kind::NewPr => (Icon::Plus, t.amber),
                        Kind::Held => (Icon::Cross, t.muted),
                        Kind::Reply => (Icon::Comment, t.amber),
                        Kind::Push => (Icon::Commit, t.amber),
                    };
                    icon.paint(
                        ui,
                        Rect::from_center_size(rect.center(), Vec2::splat(13.0)),
                        colour,
                    );
                    Sides::new().shrink_left().truncate().show(
                        ui,
                        |ui| {
                            ui.add(selectable(text));
                        },
                        |ui| {
                            ui.add_space(theme::PAD);
                            ui.label(RichText::new(time).color(t.muted));
                        },
                    );
                });
            }
        });
    }

    pub fn logs(ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        Self::scroll(ui, |ui| {
            for line in data::LOGS {
                ui.horizontal(|ui| {
                    ui.set_height(theme::ROW - 2.0);
                    ui.add_space(theme::PAD);
                    let colour = if line.contains(" warn ") {
                        t.amber
                    } else {
                        t.muted
                    };
                    ui.add(selectable(RichText::new(line).monospace().color(colour)));
                });
            }
        });
    }

    pub fn sessions(ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        Self::scroll(ui, |ui| {
            for (name, what, age, tone) in data::SESSIONS {
                ui.horizontal(|ui| {
                    ui.set_height(theme::ROW + 2.0);
                    ui.add_space(theme::PAD);
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(14.0, theme::ROW), Sense::hover());
                    widgets::dot(
                        ui,
                        Pos2::new(rect.center().x, rect.center().y),
                        if tone == Tone::Blue { t.blue } else { t.muted },
                    );
                    ui.add(selectable(
                        RichText::new(name).font(theme::semibold(theme::BODY)),
                    ));
                    ui.add(selectable(RichText::new(what).color(t.muted)));
                    if !age.is_empty() {
                        ui.label(RichText::new(age).color(t.muted));
                    }
                });
            }
        });
    }
}

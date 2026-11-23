// The bottom tab that is still a plain list of sample data: Recent (what happened).
use crate::data::{self, Kind};
use eframe::egui::{containers::Sides, Rect, RichText, ScrollArea, Sense, Ui, Vec2};
use prw_ui::icons::Icon;
use prw_ui::theme;
use prw_ui::widgets::selectable;

/// The plain list under the panes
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
}

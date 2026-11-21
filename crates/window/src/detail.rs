// The detail pane: the picked PR's title and state, then its Stages, Findings, Checks and Events, each in a fold.
use crate::data::{self, Check, Event, Finding, Pr, Stage};
use crate::state::State;
use eframe::egui::{
    self, containers::Sides, Margin, Pos2, Rect, RichText, ScrollArea, Sense, Ui, Vec2,
};
use prw_ui::icons::Icon;
use prw_ui::theme;
use prw_ui::widgets::{self, selectable};

/// The detail pane, over the window's state
pub struct Detail<'a> {
    pub state: &'a mut State,
}

impl Detail<'_> {
    pub fn ui(&mut self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let Some(pr) = self.state.selected.and_then(data::find) else {
            ui.add_space(12.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Pick a pull request in the list").color(t.muted))
            });
            return;
        };
        let detail = data::detail(pr);
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                egui::Frame::new()
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| Self::head(ui, pr, detail.size));
                let counts = [
                    format!("{} of {}", detail.stages.len(), detail.stages.len()),
                    pr.findings.len().to_string(),
                    detail.checks.len().to_string(),
                    detail.events.len().to_string(),
                ];
                let titles = ["Stages", "Findings", "Checks", "Events"];
                for (i, title) in titles.iter().enumerate() {
                    let mut open = self.state.detail_open[i];
                    widgets::fold_header(ui, title, &counts[i], "", &mut open);
                    self.state.detail_open[i] = open;
                    if open {
                        match i {
                            0 => detail.stages.iter().for_each(|s| Self::stage(ui, s)),
                            1 => Self::findings(ui, pr.findings, 14.0),
                            2 => detail.checks.iter().for_each(|c| Self::check(ui, c)),
                            _ => detail.events.iter().for_each(|e| Self::event(ui, e)),
                        }
                    }
                }
            });
    }

    fn head(ui: &mut Ui, pr: &Pr, size: &str) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal(|ui| {
            ui.add(selectable(
                RichText::new(pr.title).font(theme::semibold(theme::TITLE)),
            ));
            if pr.failed_check {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                Icon::Cross.paint(ui, rect, t.red);
            }
        });
        ui.add_space(2.0);
        ui.add(selectable(
            RichText::new(format!(
                "{} #{} · by {} · {} · {}",
                pr.repo, pr.num, pr.author, pr.age, size
            ))
            .color(t.muted),
        ));
        ui.add_space(2.0);
        ui.add(selectable(RichText::new(pr.state).color(pr.tone.colour(t))));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::Button::new(RichText::new("Review now").color(t.blue))
                    .fill(t.blue_wash)
                    .stroke(egui::Stroke::new(1.0, t.blue_edge)),
            );
            widgets::link(ui, "Open on GitHub", true);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new("5 of 15").color(t.muted));
            });
        });
    }

    /// One line of a fold: an optional icon, words at the left, words at the right
    fn row(
        ui: &mut Ui,
        icon: Option<(Icon, egui::Color32)>,
        left: impl FnOnce(&mut Ui),
        right: impl FnOnce(&mut Ui),
    ) {
        ui.horizontal(|ui| {
            ui.set_height(theme::ROW);
            ui.add_space(14.0);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, theme::ROW), Sense::hover());
            if let Some((icon, colour)) = icon {
                icon.paint(
                    ui,
                    Rect::from_center_size(
                        Pos2::new(rect.center().x, rect.center().y),
                        Vec2::splat(12.0),
                    ),
                    colour,
                );
            }
            Sides::new().shrink_left().truncate().show(ui, left, |ui| {
                ui.add_space(theme::PAD);
                right(ui);
            });
        });
    }

    fn stage(ui: &mut Ui, s: &Stage) {
        let t = theme::tokens(ui.ctx());
        Self::row(
            ui,
            Some((Icon::Check, t.green)),
            |ui| {
                ui.add(selectable(
                    RichText::new(s.name).font(theme::semibold(theme::BODY)),
                ));
                ui.add(selectable(RichText::new(s.note).color(t.muted)));
            },
            |ui| {
                ui.add(selectable(RichText::new(s.time).color(t.muted)));
            },
        );
    }

    fn check(ui: &mut Ui, c: &Check) {
        let t = theme::tokens(ui.ctx());
        let icon = if c.passed {
            (Icon::Check, t.green)
        } else {
            (Icon::Cross, t.red)
        };
        Self::row(
            ui,
            Some(icon),
            |ui| {
                ui.add(selectable(
                    RichText::new(c.name).font(theme::semibold(theme::BODY)),
                ));
                ui.add(selectable(RichText::new(c.note).color(t.muted)));
            },
            |ui| {
                if c.log {
                    widgets::link(ui, "Log", true);
                }
            },
        );
    }

    fn event(ui: &mut Ui, e: &Event) {
        let t = theme::tokens(ui.ctx());
        Self::row(
            ui,
            None,
            |ui| {
                ui.add(selectable(e.text));
            },
            |ui| {
                ui.add(selectable(RichText::new(e.time).color(t.muted)));
            },
        );
    }

    /// The findings of a PR: a dot, the words (selectable), the file at the right
    pub fn findings(ui: &mut Ui, findings: &[Finding], indent: f32) {
        let t = theme::tokens(ui.ctx());
        for finding in findings {
            ui.horizontal(|ui| {
                ui.set_height(20.0);
                ui.add_space(indent);
                let (dot_rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 20.0), Sense::hover());
                widgets::dot(ui, dot_rect.center(), finding.tone.colour(t));
                Sides::new().shrink_left().truncate().show(
                    ui,
                    |ui| {
                        ui.add(selectable(finding.text));
                    },
                    |ui| {
                        ui.add_space(theme::PAD);
                        ui.add(selectable(RichText::new(finding.place).color(t.muted)));
                    },
                );
            });
        }
    }
}

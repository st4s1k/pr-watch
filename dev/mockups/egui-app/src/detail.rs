// The detail pane: the picked PR's title and state, then its Stages, Findings, Checks and Events, each in a fold.
use crate::data::{self, Check, Event, Pr, Stage};
use crate::fonts;
use crate::icons::Icon;
use crate::state::State;
use crate::theme;
use crate::widgets::{self, selectable};
use eframe::egui::{
    self, containers::Sides, Margin, Pos2, Rect, RichText, ScrollArea, Sense, Ui, Vec2,
};

pub fn ui(ui: &mut Ui, state: &mut State) {
    let Some(pr) = state.selected.and_then(data::find) else {
        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("Pick a pull request in the list").color(theme::MUTED))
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
                .show(ui, |ui| head(ui, pr, detail.size));
            let counts = [
                format!("{} of {}", detail.stages.len(), detail.stages.len()),
                pr.findings.len().to_string(),
                detail.checks.len().to_string(),
                detail.events.len().to_string(),
            ];
            let titles = ["Stages", "Findings", "Checks", "Events"];
            for (i, title) in titles.iter().enumerate() {
                let mut open = state.detail_open[i];
                widgets::fold_header(ui, title, &counts[i], "", &mut open);
                state.detail_open[i] = open;
                if open {
                    match i {
                        0 => detail.stages.iter().for_each(|s| stage(ui, s)),
                        1 => widgets::findings(ui, pr.findings, 14.0),
                        2 => detail.checks.iter().for_each(|c| check(ui, c)),
                        _ => detail.events.iter().for_each(|e| event(ui, e)),
                    }
                }
            }
        });
}

fn head(ui: &mut Ui, pr: &Pr, size: &str) {
    ui.horizontal(|ui| {
        ui.add(selectable(
            RichText::new(pr.title).font(fonts::semibold(theme::TITLE)),
        ));
        if pr.failed_check {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
            Icon::Cross.paint(ui, rect, theme::RED);
        }
    });
    ui.add_space(2.0);
    ui.add(selectable(
        RichText::new(format!(
            "{} #{} · by {} · {} · {}",
            pr.repo, pr.num, pr.author, pr.age, size
        ))
        .color(theme::MUTED),
    ));
    ui.add_space(2.0);
    ui.add(selectable(RichText::new(pr.state).color(pr.tone.colour())));
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add(
            egui::Button::new(RichText::new("Review now").color(theme::BLUE))
                .fill(theme::BLUE_WASH)
                .stroke(egui::Stroke::new(1.0, theme::BLUE_EDGE)),
        );
        widgets::link(ui, "Open on GitHub", true);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new("5 of 15").color(theme::MUTED));
        });
    });
}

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
    row(
        ui,
        Some((Icon::Check, theme::GREEN)),
        |ui| {
            ui.add(selectable(
                RichText::new(s.name).font(fonts::semibold(theme::BODY)),
            ));
            ui.add(selectable(RichText::new(s.note).color(theme::MUTED)));
        },
        |ui| {
            ui.add(selectable(RichText::new(s.time).color(theme::MUTED)));
        },
    );
}

fn check(ui: &mut Ui, c: &Check) {
    let icon = if c.passed {
        (Icon::Check, theme::GREEN)
    } else {
        (Icon::Cross, theme::RED)
    };
    row(
        ui,
        Some(icon),
        |ui| {
            ui.add(selectable(
                RichText::new(c.name).font(fonts::semibold(theme::BODY)),
            ));
            ui.add(selectable(RichText::new(c.note).color(theme::MUTED)));
        },
        |ui| {
            if c.log {
                widgets::link(ui, "Log", true);
            }
        },
    );
}

fn event(ui: &mut Ui, e: &Event) {
    row(
        ui,
        None,
        |ui| {
            ui.add(selectable(e.text));
        },
        |ui| {
            ui.add(selectable(RichText::new(e.time).color(theme::MUTED)));
        },
    );
}

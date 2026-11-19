// The main list: a fold for each group, a dense row for each PR. A click opens the row in place and fills the detail pane.
use crate::data::{self, Group, Pr};
use crate::fonts;
use crate::icons::Icon;
use crate::state::State;
use crate::theme;
use crate::widgets;
use eframe::egui::{
    self, text::LayoutJob, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, TextFormat, Ui,
    WidgetInfo,
};

const CHIP: egui::Vec2 = egui::vec2(52.0, 18.0);
const GAP: f32 = 12.0;

pub fn ui(ui: &mut Ui, state: &mut State) {
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for group in Group::ALL {
                let prs: Vec<&Pr> = data::in_group(group)
                    .filter(|p| {
                        state
                            .repo_filter
                            .is_none_or(|r| p.repo == data::REPOS[r].name)
                    })
                    .collect();
                let index = State::group_index(group);
                let mut open = state.group_open[index];
                widgets::fold_header(
                    ui,
                    group.title(),
                    &prs.len().to_string(),
                    group.note(),
                    &mut open,
                );
                state.group_open[index] = open;
                if open {
                    for pr in prs {
                        row(ui, state, pr);
                    }
                }
            }
        });
}

fn row(ui: &mut Ui, state: &mut State, pr: &Pr) {
    let opened = state.opened.contains(&pr.num);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::ROW), Sense::click());
    response.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, opened, pr.title));
    if response.clicked() {
        if !state.opened.remove(&pr.num) {
            state.opened.insert(pr.num);
        }
        state.selected = Some(pr.num);
    }
    if state.selected == Some(pr.num) {
        ui.painter().rect_filled(rect, 0.0, theme::SELECTED);
    } else if response.hovered() {
        ui.painter().rect_filled(rect, 0.0, theme::HOVER);
    }
    if !opened {
        ui.painter()
            .hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, theme::HAIR));
    }
    let cy = rect.center().y;
    widgets::caret(
        ui,
        Pos2::new(rect.left() + theme::PAD + theme::CARET / 2.0, cy),
        opened,
    );
    widgets::mark(
        ui,
        Pos2::new(rect.left() + theme::PAD + theme::CARET + 10.0, cy),
        pr.mark,
    );

    // The right side first (the chip, then the state words), so the left side knows how much room it has
    let mut right = rect.right() - theme::PAD;
    if pr.stages {
        let chip = Rect::from_min_size(Pos2::new(right - CHIP.x, cy - CHIP.y / 2.0), CHIP);
        widgets::chip(ui, chip, "Stages");
        right = chip.left() - 8.0;
    }
    let left = rect.left() + theme::PAD + theme::CARET + 26.0;
    let state_font = fonts::semibold(theme::BODY);
    let natural = ui
        .painter()
        .layout_no_wrap(pr.state.to_owned(), state_font.clone(), pr.tone.colour())
        .size()
        .x;
    let state_w = natural.min((right - left) * 0.42);
    let state = widgets::truncated(ui, pr.state, state_font, pr.tone.colour(), state_w);
    ui.painter().galley(
        Pos2::new(right - state.size().x, cy - state.size().y / 2.0),
        state,
        pr.tone.colour(),
    );

    let room = right - state_w - GAP - left;
    let truncated = title_and_meta(ui, pr, left, cy, room);
    if truncated || natural > state_w {
        response.on_hover_text(format!(
            "{} · {} #{} · by {} · {} · {}",
            pr.title, pr.repo, pr.num, pr.author, pr.age, pr.state
        ));
    }
    if opened {
        opened_lines(ui, pr);
    }
}

/// The title, a red cross when a check failed, then "repo #num · by author · age". Each ends with "…" when the room is
/// short, the meta first. Returns whether anything was cut.
fn title_and_meta(ui: &Ui, pr: &Pr, left: f32, cy: f32, room: f32) -> bool {
    let cross = if pr.failed_check { 18.0 } else { 0.0 };
    let title_font = fonts::semibold(theme::BODY);
    let title_natural = ui
        .painter()
        .layout_no_wrap(pr.title.to_owned(), title_font.clone(), theme::TEXT)
        .size()
        .x;
    let title = widgets::truncated(
        ui,
        pr.title,
        title_font,
        theme::TEXT,
        (title_natural).min(room - cross),
    );
    let mut x = left;
    ui.painter().galley(
        Pos2::new(x, cy - title.size().y / 2.0),
        title.clone(),
        theme::TEXT,
    );
    x += title.size().x;
    if pr.failed_check {
        Icon::Cross.paint(
            ui,
            Rect::from_center_size(Pos2::new(x + 10.0, cy), egui::Vec2::splat(11.0)),
            theme::RED,
        );
        x += cross;
    }
    let meta_room = left + room - x - 10.0;
    let mut cut = title.size().x < title_natural;
    if meta_room > 24.0 {
        let meta = meta_job(pr, meta_room);
        let galley = ui.painter().layout_job(meta);
        cut |=
            galley.rows.first().is_some_and(|r| r.ends_with_newline) || galley.size().x > meta_room;
        ui.painter().galley(
            Pos2::new(x + 10.0, cy - galley.size().y / 2.0),
            galley,
            theme::MUTED,
        );
    } else {
        cut = true;
    }
    cut
}

/// "api #209 · by James Okafor · 1 h": the repo bold, the rest muted
fn meta_job(pr: &Pr, width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.append(
        pr.repo,
        0.0,
        TextFormat::simple(fonts::semibold(theme::BODY), theme::TEXT),
    );
    let rest = format!(" #{} · by {} · {}", pr.num, pr.author, pr.age);
    job.append(
        &rest,
        0.0,
        TextFormat::simple(fonts::regular(theme::BODY), theme::MUTED),
    );
    job.wrap.max_width = width;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job
}

/// What an opened row adds under its line: the review line with its buttons, then the findings
fn opened_lines(ui: &mut Ui, pr: &Pr) {
    let indent = theme::PAD + theme::CARET + 26.0;
    ui.horizontal(|ui| {
        ui.set_height(theme::ROW);
        ui.add_space(indent);
        ui.label(RichText::new(pr.review).color(theme::MUTED));
        if pr.skip {
            widgets::link(ui, "Skip", false);
        }
        widgets::link(ui, "Open on GitHub", true);
        if pr.num == 209 {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(theme::PAD);
                ui.add(
                    egui::Button::new(RichText::new("Next ›").color(theme::BLUE))
                        .fill(theme::BLUE_WASH)
                        .stroke(Stroke::new(1.0, theme::BLUE_EDGE)),
                );
                ui.label(RichText::new("1 of 2").color(theme::MUTED));
            });
        }
    });
    widgets::findings(ui, pr.findings, indent);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 4.0), Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, theme::HAIR));
}

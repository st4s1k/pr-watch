// The main list: a fold for each group, a dense row for each PR. A click opens the row in place and fills the detail pane.
use crate::data::{self, Group, Pr};
use crate::state::State;
use eframe::egui::{
    self, text::LayoutJob, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, TextFormat, Ui,
    WidgetInfo,
};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Palette};
use prw_ui::widgets;

const CHIP: egui::Vec2 = egui::vec2(52.0, 18.0);
const GAP: f32 = 12.0;

/// The list pane, over the window's state
pub struct List<'a> {
    pub state: &'a mut State,
}

impl List<'_> {
    pub fn ui(&mut self, ui: &mut Ui) {
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for group in Group::ALL {
                    let prs: Vec<&Pr> = data::in_group(group)
                        .filter(|p| {
                            self.state
                                .repo_filter
                                .is_none_or(|r| p.repo == data::REPOS[r].name)
                        })
                        .collect();
                    let index = State::group_index(group);
                    let mut open = self.state.group_open[index];
                    widgets::fold_header(
                        ui,
                        group.title(),
                        &prs.len().to_string(),
                        group.note(),
                        &mut open,
                    );
                    self.state.group_open[index] = open;
                    if open {
                        for pr in prs {
                            self.row(ui, pr);
                        }
                    }
                }
            });
    }

    fn row(&mut self, ui: &mut Ui, pr: &Pr) {
        let t = theme::tokens(ui.ctx());
        let opened = self.state.opened.contains(&pr.num);
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::ROW), Sense::click());
        response.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, opened, pr.title));
        if response.clicked() {
            if !self.state.opened.remove(&pr.num) {
                self.state.opened.insert(pr.num);
            }
            self.state.selected = Some(pr.num);
        }
        if self.state.selected == Some(pr.num) {
            ui.painter().rect_filled(rect, 0.0, t.selected);
        } else if response.hovered() {
            ui.painter().rect_filled(rect, 0.0, t.hover);
        }
        if !opened {
            ui.painter()
                .hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, t.hair));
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
        let state_font = theme::semibold(theme::BODY);
        let state_colour = pr.tone.colour(t);
        let natural = ui
            .painter()
            .layout_no_wrap(pr.state.to_owned(), state_font.clone(), state_colour)
            .size()
            .x;
        let state_w = natural.min((right - left) * 0.42);
        let state = widgets::truncated(ui, pr.state, state_font, state_colour, state_w);
        ui.painter().galley(
            Pos2::new(right - state.size().x, cy - state.size().y / 2.0),
            state,
            state_colour,
        );

        let room = right - state_w - GAP - left;
        let truncated = Self::title_and_meta(ui, pr, left, cy, room);
        if truncated || natural > state_w {
            response.on_hover_text(format!(
                "{} · {} #{} · by {} · {} · {}",
                pr.title, pr.repo, pr.num, pr.author, pr.age, pr.state
            ));
        }
        if opened {
            Self::opened_lines(ui, pr);
        }
    }

    /// The title, a red cross when a check failed, then "repo #num · by author · age". Each ends with "…" when the room is
    /// short, the meta first. Returns whether anything was cut.
    fn title_and_meta(ui: &Ui, pr: &Pr, left: f32, cy: f32, room: f32) -> bool {
        let t = theme::tokens(ui.ctx());
        let cross = if pr.failed_check { 18.0 } else { 0.0 };
        let title_font = theme::semibold(theme::BODY);
        let title_natural = ui
            .painter()
            .layout_no_wrap(pr.title.to_owned(), title_font.clone(), t.text)
            .size()
            .x;
        let title = widgets::truncated(
            ui,
            pr.title,
            title_font,
            t.text,
            (title_natural).min(room - cross),
        );
        let mut x = left;
        ui.painter().galley(
            Pos2::new(x, cy - title.size().y / 2.0),
            title.clone(),
            t.text,
        );
        x += title.size().x;
        if pr.failed_check {
            Icon::Cross.paint(
                ui,
                Rect::from_center_size(Pos2::new(x + 10.0, cy), egui::Vec2::splat(11.0)),
                t.red,
            );
            x += cross;
        }
        let meta_room = left + room - x - 10.0;
        let mut cut = title.size().x < title_natural;
        if meta_room > 24.0 {
            let meta = Self::meta_job(t, pr, meta_room);
            let galley = ui.painter().layout_job(meta);
            cut |= galley.rows.first().is_some_and(|r| r.ends_with_newline)
                || galley.size().x > meta_room;
            ui.painter().galley(
                Pos2::new(x + 10.0, cy - galley.size().y / 2.0),
                galley,
                t.muted,
            );
        } else {
            cut = true;
        }
        cut
    }

    /// "api #209 · by James Okafor · 1 h": the repo bold, the rest muted
    fn meta_job(t: &Palette, pr: &Pr, width: f32) -> LayoutJob {
        let mut job = LayoutJob::default();
        job.append(
            pr.repo,
            0.0,
            TextFormat::simple(theme::semibold(theme::BODY), t.text),
        );
        let rest = format!(" #{} · by {} · {}", pr.num, pr.author, pr.age);
        job.append(
            &rest,
            0.0,
            TextFormat::simple(theme::regular(theme::BODY), t.muted),
        );
        job.wrap.max_width = width;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job
    }

    /// What an opened row adds under its line: the review line with its buttons, then the findings
    fn opened_lines(ui: &mut Ui, pr: &Pr) {
        let t = theme::tokens(ui.ctx());
        let indent = theme::PAD + theme::CARET + 26.0;
        ui.horizontal(|ui| {
            ui.set_height(theme::ROW);
            ui.add_space(indent);
            ui.label(RichText::new(pr.review).color(t.muted));
            if pr.skip {
                widgets::link(ui, "Skip", false);
            }
            widgets::link(ui, "Open on GitHub", true);
            if pr.num == 209 {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(theme::PAD);
                    ui.add(
                        egui::Button::new(RichText::new("Next ›").color(t.blue))
                            .fill(t.blue_wash)
                            .stroke(Stroke::new(1.0, t.blue_edge)),
                    );
                    ui.label(RichText::new("1 of 2").color(t.muted));
                });
            }
        });
        crate::detail::Detail::findings(ui, pr.findings, indent);
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 4.0), Sense::hover());
        ui.painter()
            .hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, t.hair));
    }
}

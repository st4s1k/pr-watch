// The menu-bar panel, drawn: Power at the far left and, at the right, the check interval and Check now; the state in full under a
// line; four count tiles that pick the list under them (one line a row: repo, title, how it stands); then native-menu rows: the
// switches, the window's panes and Quit. A question (Shut down, Quit) stands in place of the state and the tiles. It draws what
// `prw` says (`PanelAnswer`) and hands back what was pressed; `PanelState` does it.
use crate::pane::Pane;
use crate::panel::{PanelAnswer, PanelRow, PanelTile};
use crate::panelstate::{PanelAsk, PanelGo, PanelState};
use eframe::egui::{
    self, Align, Align2, CursorIcon, Frame, Layout, Margin, Rect, Response, RichText, Role, Sense,
    Stroke, Ui, Vec2, WidgetInfo,
};
use prw_ui::controls::{self, Barred};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Tone};
use prw_ui::widgets;

/// The panel's picture.
pub struct PanelView;

impl PanelView {
    /// Draws the panel in `ui` (as wide as `theme::PANEL_WIDTH`) and gives what a press asked. `checking` is a check that runs:
    /// Check now waits for it.
    pub fn show(ui: &mut Ui, state: &PanelState, checking: bool) -> Option<PanelGo> {
        let fill = ui.visuals().panel_fill;
        ui.painter().rect_filled(ui.max_rect(), 0.0, fill);
        ui.set_width(theme::PANEL_WIDTH);
        let Some(answer) = &state.answer else {
            Self::waiting(ui, state.lost.as_deref());
            return None;
        };
        let mut go = Self::tool(ui, answer, checking);
        if let Some(ask) = state.asking {
            go = go.or(Self::ask(ui, ask, answer));
            ui.add_space(theme::SMALL_GAP);
            return go;
        }
        Self::status(
            ui,
            answer,
            state.failed.as_deref().or(state.lost.as_deref()),
        );
        if !answer.off {
            go = go.or(Self::tiles(ui, answer, &state.pick));
            if let Some(tile) = answer.tiles.iter().find(|tile| tile.id == state.pick) {
                go = go.or(Self::list(ui, tile));
            }
            go = go.or(Self::switches(ui, answer));
        }
        go = go.or(Self::menu(ui, answer));
        ui.add_space(theme::SMALL_GAP);
        go
    }

    /// Before the first answer: nothing to show yet, or why not.
    fn waiting(ui: &mut Ui, failed: Option<&str>) {
        let t = theme::tokens(ui.ctx());
        ui.add_space(theme::WIDE_GAP);
        match failed {
            Some(why) => ui.colored_label(t.red, why),
            None => ui.colored_label(t.muted, "Starting…"),
        };
        ui.add_space(theme::WIDE_GAP);
    }

    /// A row of the panel's own width.
    fn row(ui: &mut Ui, height: f32) -> (Rect, Response) {
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click())
    }

    /// Line one, buttons only: Power at the far left, the interval and Check now at the right. Shut down: Power alone.
    fn tool(ui: &mut Ui, answer: &PanelAnswer, checking: bool) -> Option<PanelGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        let frame =
            Frame::new().inner_margin(Margin::symmetric(theme::DETAIL_PAD_X, theme::DETAIL_PAD_Y));
        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                let name = if answer.off { "Power on" } else { "Shut down" };
                let power = widgets::icon_button(ui, Icon::Power, name, false);
                ui.painter().rect(
                    power.rect,
                    theme::corner(),
                    t.red_wash,
                    Stroke::new(1.0, t.red_edge),
                    egui::StrokeKind::Inside,
                );
                Icon::Power.paint(
                    ui,
                    Rect::from_center_size(power.rect.center(), Vec2::splat(theme::ICON)),
                    t.red,
                );
                if power.clicked() {
                    go = Some(PanelGo::Power);
                }
                if answer.off {
                    return;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let check = egui::Button::new(
                        RichText::new("Check now")
                            .color(t.green)
                            .font(theme::semibold(theme::BODY)),
                    )
                    .fill(t.green_wash)
                    .stroke(Stroke::new(1.0, t.green_edge))
                    .min_size(egui::vec2(theme::NO_GAP, theme::HEAD_ROW));
                    if ui.add_enabled(!checking, check).clicked() {
                        go = Some(PanelGo::CheckNow);
                    }
                    if let Some(seconds) = Self::interval(ui, answer) {
                        go = Some(PanelGo::Every(seconds));
                    }
                });
            });
        });
        go
    }

    /// The check interval's dropdown: the one in force, then the presets.
    fn interval(ui: &mut Ui, answer: &PanelAnswer) -> Option<i64> {
        let options: Vec<String> = answer.presets.iter().map(|p| p.text.clone()).collect();
        let chevron = |ui: &Ui, rect: Rect, open: bool| widgets::caret(ui, rect.center(), open);
        let picked = controls::dropdown_with(
            ui,
            "Check every",
            &answer.every(),
            &options,
            &[],
            Some("How often PR Watch checks GitHub"),
            &Barred::default(),
            chevron,
        )?;
        answer
            .presets
            .iter()
            .find(|preset| preset.text == picked)
            .map(|preset| preset.seconds)
    }

    /// Line two: the state in full under a line, a dot in its colour, and what waits for you under it.
    fn status(ui: &mut Ui, answer: &PanelAnswer, failed: Option<&str>) {
        let t = theme::tokens(ui.ctx());
        ui.separator();
        let frame =
            Frame::new().inner_margin(Margin::symmetric(theme::DETAIL_PAD_X, theme::DETAIL_PAD_Y));
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                controls::dot(ui, answer.state.tone.tone().colour(t), true);
                ui.label(RichText::new(&answer.state.text).font(theme::semibold(theme::BODY)));
                if let Some(since) = &answer.state.since {
                    ui.label(RichText::new(format!("since {since}")).color(t.muted));
                }
            });
            if answer.off {
                ui.label(
                    RichText::new("Nothing is checked or reviewed until you power it on.")
                        .color(t.muted)
                        .font(theme::regular(theme::BADGE_TEXT)),
                );
            } else {
                let tone = if answer.needs_you > 0 {
                    Tone::Amber
                } else {
                    Tone::Muted
                };
                ui.label(RichText::new(&answer.line).color(tone.colour(t)));
            }
            if let Some(why) = failed {
                ui.label(RichText::new(why).color(t.red));
            }
        });
        ui.separator();
    }

    /// The four tiles: a count and its word each; a click picks the list under them.
    fn tiles(ui: &mut Ui, answer: &PanelAnswer, pick: &str) -> Option<PanelGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        let frame =
            Frame::new().inner_margin(Margin::symmetric(theme::DETAIL_PAD_X, theme::DETAIL_PAD_Y));
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            let gap = theme::SMALL_GAP;
            let width = (ui.available_width() - gap * 3.0) / 4.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for tile in &answer.tiles {
                    let picked = tile.id == pick;
                    let (rect, response) = ui.allocate_exact_size(
                        Vec2::new(width, theme::HEAD_ROW + theme::ROW),
                        Sense::click(),
                    );
                    let name = format!("{}, {}", tile.name, tile.count);
                    response.widget_info(|| {
                        WidgetInfo::selected(Role::Tab, true, picked, name.as_str())
                    });
                    let fill = if picked {
                        t.selected
                    } else if response.hovered() {
                        t.hover
                    } else {
                        t.bg
                    };
                    let edge = if picked { t.green_edge } else { t.hair };
                    ui.painter().rect(
                        rect,
                        theme::corner(),
                        fill,
                        Stroke::new(1.0, edge),
                        egui::StrokeKind::Inside,
                    );
                    let count_colour = match (tile.count, tile.id.as_str()) {
                        (0, _) => t.dim,
                        (_, "me") => t.green,
                        (_, "mine") if Self::findings(answer) => t.blue,
                        _ => t.text,
                    };
                    let pad = theme::SMALL_GAP;
                    ui.painter().text(
                        rect.left_top() + Vec2::new(pad, theme::TIGHT_GAP),
                        Align2::LEFT_TOP,
                        tile.count.to_string(),
                        theme::semibold(theme::HEADING),
                        count_colour,
                    );
                    ui.painter().text(
                        rect.left_bottom() + Vec2::new(pad, -theme::TIGHT_GAP),
                        Align2::LEFT_BOTTOM,
                        &tile.name,
                        theme::regular(theme::BADGE_TEXT),
                        t.muted,
                    );
                    if response.clicked() {
                        go = Some(PanelGo::Pick(tile.id.clone()));
                    }
                    response.on_hover_cursor(CursorIcon::PointingHand);
                }
            });
        });
        go
    }

    /// Whether a PR of yours has findings open (`prw` marks the tile by the state it says).
    fn findings(answer: &PanelAnswer) -> bool {
        answer
            .tiles
            .iter()
            .filter(|tile| tile.id == "mine")
            .flat_map(|tile| &tile.rows)
            .any(|row| row.right.tone == crate::panel::PanelTone::Amber)
    }

    /// The picked tile's caption and its first rows, then "+3 more".
    fn list(ui: &mut Ui, tile: &PanelTile) -> Option<PanelGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        if tile.rows.is_empty() {
            return None;
        }
        ui.horizontal(|ui| {
            ui.add_space(theme::DETAIL_PAD_X.into());
            ui.label(
                RichText::new(&tile.caption)
                    .color(t.muted)
                    .font(theme::regular(theme::BADGE_TEXT)),
            );
        });
        for row in &tile.rows {
            if let Some(url) = Self::pr_row(ui, row) {
                go = Some(PanelGo::Url(url));
            }
        }
        if tile.more > 0 {
            let pane = if tile.id == "me" {
                Pane::Reviews
            } else if tile.id == "mine" {
                Pane::List
            } else {
                Pane::Queue
            };
            let (rect, response) = Self::row(ui, theme::ROW);
            let name = format!("{} more, in the window", tile.more);
            response.widget_info(|| WidgetInfo::labeled(Role::Link, true, name.as_str()));
            ui.painter().text(
                rect.left_center() + Vec2::new(theme::DETAIL_PAD_X.into(), theme::NO_GAP),
                Align2::LEFT_CENTER,
                format!("+{} more", tile.more),
                theme::regular(theme::BODY),
                if response.hovered() { t.text } else { t.blue },
            );
            if response.clicked() {
                go = Some(PanelGo::Pane(pane));
            }
        }
        go
    }

    /// One PR: its repo, its title cut to what is left and how it stands at the right. A click opens it on GitHub.
    fn pr_row(ui: &mut Ui, row: &PanelRow) -> Option<String> {
        let t = theme::tokens(ui.ctx());
        let (rect, response) = Self::row(ui, theme::ROW);
        let name = format!(
            "{} #{} {}, {}",
            row.repo, row.number, row.title, row.right.text
        );
        response.widget_info(|| WidgetInfo::labeled(Role::Link, true, name.as_str()));
        if response.hovered() {
            ui.painter().rect_filled(rect, 0.0, t.hover);
        }
        let pad = f32::from(theme::DETAIL_PAD_X);
        let right = ui.painter().layout_no_wrap(
            row.right.text.clone(),
            theme::regular(theme::BADGE_TEXT),
            row.right.tone.tone().colour(t),
        );
        let right_x = rect.right() - pad - right.size().x;
        let repo = ui.painter().layout_no_wrap(
            row.repo.clone(),
            theme::semibold(theme::BADGE_TEXT),
            t.muted,
        );
        let title_x = rect.left() + pad + repo.size().x + theme::SMALL_GAP;
        let title = widgets::truncated(
            ui,
            &row.title,
            theme::regular(theme::BODY),
            t.text,
            right_x - title_x - theme::SMALL_GAP,
        );
        let middle = rect.center().y;
        ui.painter().galley(
            egui::pos2(rect.left() + pad, middle - repo.size().y / 2.0),
            repo,
            t.muted,
        );
        ui.painter().galley(
            egui::pos2(title_x, middle - title.size().y / 2.0),
            title,
            t.text,
        );
        ui.painter().galley(
            egui::pos2(right_x, middle - right.size().y / 2.0),
            right,
            t.muted,
        );
        let hover = format!("{} #{}: {}", row.repo, row.number, row.title);
        let response = response
            .on_hover_text(hover)
            .on_hover_cursor(CursorIcon::PointingHand);
        response.clicked().then(|| row.url.clone())
    }

    /// The switches: its name at the left, the switch at the right.
    fn switches(ui: &mut Ui, answer: &PanelAnswer) -> Option<PanelGo> {
        let mut go = None;
        ui.separator();
        for one in &answer.switches {
            let mut on = one.on;
            ui.horizontal(|ui| {
                ui.add_space(theme::DETAIL_PAD_X.into());
                ui.label(&one.name);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(theme::DETAIL_PAD_X.into());
                    if widgets::switch(ui, &mut on, &one.name).clicked() {
                        go = Some(PanelGo::Switch {
                            id: one.id.clone(),
                            on,
                        });
                    }
                });
            });
        }
        go
    }

    /// The window's own rows: PR Watch's window, Errors with its count, Settings and Quit.
    fn menu(ui: &mut Ui, answer: &PanelAnswer) -> Option<PanelGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.separator();
        if let Some(update) = &answer.update {
            ui.horizontal(|ui| {
                ui.add_space(theme::DETAIL_PAD_X.into());
                ui.label(RichText::new(&update.version).font(theme::semibold(theme::BODY)));
                ui.label(RichText::new("is out").color(t.muted));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(theme::DETAIL_PAD_X.into());
                    if widgets::link(ui, "Update", false).clicked() {
                        go = Some(PanelGo::Update);
                    }
                });
            });
            ui.separator();
        }
        let errors = answer.errors.open;
        let errors_name = if errors > 0 {
            format!("Errors, {errors} open")
        } else {
            "Errors".to_string()
        };
        let rows = [
            ("Open PR Watch", None, Some(PanelGo::Pane(Pane::List))),
            ("Logs", None, Some(PanelGo::Pane(Pane::Logs))),
            (
                errors_name.as_str(),
                (errors > 0).then(|| errors.to_string()),
                Some(PanelGo::Pane(Pane::Errors)),
            ),
            ("Sessions", None, Some(PanelGo::Pane(Pane::Sessions))),
            ("Settings…", None, Some(PanelGo::Pane(Pane::Settings))),
            ("Quit PR Watch", None, Some(PanelGo::Quit)),
        ];
        for (name, note, press) in rows {
            let (rect, response) = Self::row(ui, theme::ROW);
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
            if response.hovered() {
                ui.painter().rect_filled(rect, 0.0, t.hover);
            }
            let pad = f32::from(theme::DETAIL_PAD_X);
            ui.painter().text(
                rect.left_center() + Vec2::new(pad, theme::NO_GAP),
                Align2::LEFT_CENTER,
                if name.starts_with("Errors") {
                    "Errors"
                } else {
                    name
                },
                theme::regular(theme::BODY),
                t.text,
            );
            if let Some(note) = note {
                let colour = if answer.errors.worst.as_deref() == Some("critical") {
                    t.red
                } else {
                    t.amber
                };
                ui.painter().text(
                    rect.right_center() - Vec2::new(pad, theme::NO_GAP),
                    Align2::RIGHT_CENTER,
                    note,
                    theme::semibold(theme::BADGE_TEXT),
                    colour,
                );
            }
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                go = press;
            }
        }
        ui.add_space(theme::TIGHT_GAP);
        go
    }

    /// The question that stands in place of the state and the tiles: its title, what goes, and one row for each answer.
    fn ask(ui: &mut Ui, ask: PanelAsk, answer: &PanelAnswer) -> Option<PanelGo> {
        let t = theme::tokens(ui.ctx());
        let running = !answer.running.is_empty();
        let them = if answer.running.len() == 1 {
            "it"
        } else {
            "them"
        };
        let names = answer.running.join(", ");
        let (title, sub) = match (ask, running) {
            (PanelAsk::Shutdown, false) => (
                "Shut down PR Watch?".to_string(),
                "Nothing is checked, reviewed or updated until you power it on.".to_string(),
            ),
            (PanelAsk::Shutdown, true) => (
                "Shut down PR Watch?".to_string(),
                format!("{names}: a review runs. Let {them} finish, or stop {them} now."),
            ),
            (PanelAsk::Quit, _) => (
                "Quit PR Watch?".to_string(),
                format!("A review runs ({names}). Quitting stops {them}."),
            ),
        };
        ui.separator();
        ui.add_space(theme::SMALL_GAP);
        ui.horizontal(|ui| {
            ui.add_space(theme::DETAIL_PAD_X.into());
            ui.label(RichText::new(title).font(theme::semibold(theme::BODY)));
        });
        Frame::new()
            .inner_margin(Margin::symmetric(theme::DETAIL_PAD_X, theme::NO_MARGIN))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(sub)
                        .color(t.muted)
                        .font(theme::regular(theme::BADGE_TEXT)),
                );
            });
        ui.add_space(theme::SMALL_GAP);
        let rows: Vec<(String, PanelGo, bool)> = match (ask, running) {
            (PanelAsk::Shutdown, true) => vec![
                (
                    format!("Shut down, let {them} finish"),
                    PanelGo::Sure {
                        review: Some("finish".into()),
                    },
                    true,
                ),
                (
                    format!("Shut down and stop {them}"),
                    PanelGo::Sure {
                        review: Some("stop".into()),
                    },
                    true,
                ),
                ("Cancel".into(), PanelGo::Cancel, false),
            ],
            (PanelAsk::Shutdown, false) => vec![
                ("Shut down".into(), PanelGo::Sure { review: None }, true),
                ("Cancel".into(), PanelGo::Cancel, false),
            ],
            (PanelAsk::Quit, _) => vec![
                ("Quit".into(), PanelGo::Sure { review: None }, true),
                ("Cancel".into(), PanelGo::Cancel, false),
            ],
        };
        let mut go = None;
        for (words, press, danger) in rows {
            let (rect, response) = Self::row(ui, theme::ROW);
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, words.as_str()));
            if response.hovered() {
                ui.painter()
                    .rect_filled(rect, 0.0, if danger { t.red_wash } else { t.hover });
            }
            ui.painter().text(
                rect.left_center() + Vec2::new(f32::from(theme::DETAIL_PAD_X), theme::NO_GAP),
                Align2::LEFT_CENTER,
                &words,
                theme::regular(theme::BODY),
                if danger { t.red } else { t.text },
            );
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                go = Some(press);
            }
        }
        go
    }
}

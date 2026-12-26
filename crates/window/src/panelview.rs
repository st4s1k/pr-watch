use crate::checksteps::CheckPress;
use crate::intervalmenu::IntervalMenu;
use crate::pane::Pane;
use crate::panel::{PanelAnswer, PanelRow, PanelTile, PanelToneUi};
use crate::panelstate::{PanelAsk, PanelGo, PanelState};
use eframe::egui::{
    self, text::LayoutJob, Align, Align2, Atoms, Color32, CursorIcon, Frame, Id, Label, Layout,
    Margin, Popup, Rect, Response, RichText, Role, Sense, Stroke, TextFormat, Ui, Vec2, WidgetInfo,
};
use prw_ui::buttonpopup::ButtonPopup;
use prw_ui::controls;
use prw_ui::icons::Icon;
use prw_ui::parts;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme::{self, Palette, Tone};
use prw_ui::widgets;
use std::borrow::Cow;

pub struct PanelView;

#[derive(Clone, Copy, PartialEq, Eq)]
enum StateSpot {
    FirstLine,
    OwnLine,
}

impl PanelView {
    pub fn show(ui: &mut Ui, state: &PanelState, checking: bool) -> Option<PanelGo> {
        crate::profile_fn!();
        let fill = ui.visuals().panel_fill;
        ui.painter().rect_filled(ui.max_rect(), 0.0, fill);
        ui.set_width(theme::PANEL_WIDTH);
        let Some(answer) = &state.answer else {
            Self::waiting(ui, state.lost.as_deref());
            return None;
        };
        let (mut go, state_spot) = Self::tool(ui, answer, checking);
        if let Some(ask) = state.asking {
            go = go.or(Self::ask(ui, ask, answer));
            ui.add_space(theme::SMALL_GAP);
            return go;
        }
        Self::status(
            ui,
            answer,
            state_spot,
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
        go = go.or(Self::footer(ui, answer));
        go
    }

    fn waiting(ui: &mut Ui, failed: Option<&str>) {
        let t = theme::tokens(ui.ctx());
        ui.add_space(theme::WIDE_GAP);
        match failed {
            Some(why) => ui.colored_label(t.red, why),
            None => ui.colored_label(t.muted, "Starting…"),
        };
        ui.add_space(theme::WIDE_GAP);
    }

    fn row(ui: &mut Ui, height: f32) -> (Rect, Response) {
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click())
    }

    fn divider(ui: &mut Ui) {
        ui.add_space(theme::ROW_GAP);
        ui.separator();
        ui.add_space(theme::ROW_GAP);
    }

    fn tool(ui: &mut Ui, answer: &PanelAnswer, checking: bool) -> (Option<PanelGo>, StateSpot) {
        let mut go = None;
        let frame =
            Frame::new().inner_margin(Margin::symmetric(theme::PANE_PAD, theme::PAD_MARGIN));
        let spot = frame
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::ROW_GAP;
                    if answer.off {
                        return Self::state_if_it_fits(ui, answer);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if CheckPress::of(Some(answer), checking)
                            .show(ui, |ui, words| {
                                widgets::main_button_high(ui, words, theme::HEAD_ROW)
                            })
                            .clicked()
                        {
                            go = Some(PanelGo::CheckNow);
                        }
                        if let Some(interval_go) = Self::interval(ui, answer) {
                            go = Some(interval_go);
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            Self::state_if_it_fits(ui, answer)
                        })
                        .inner
                    })
                    .inner
                })
                .inner
            })
            .inner;
        (go, spot)
    }

    fn state_if_it_fits(ui: &mut Ui, answer: &PanelAnswer) -> StateSpot {
        let t = theme::tokens(ui.ctx());
        let font = theme::semibold(theme::BODY);
        let since = answer.state.since.as_ref().map(|at| format!("since {at}"));
        let words_w = SplitRow::sum_w(
            ui,
            &[
                theme::DOT_BOX.x,
                parts::text_width(ui.ctx(), &answer.state.text, font.clone()),
                since.as_deref().map_or(0.0, |s| SplitRow::label_w(ui, s)),
            ],
        );
        if words_w > ui.available_width() {
            return StateSpot::OwnLine;
        }
        controls::dot(ui, answer.state.tone.tone().colour(t), true);
        ui.label(RichText::new(&answer.state.text).font(font));
        if let Some(since) = since {
            ui.label(RichText::new(since).color(t.muted));
        }
        StateSpot::FirstLine
    }

    fn state_on_its_own_line(ui: &mut Ui, answer: &PanelAnswer) {
        let t = theme::tokens(ui.ctx());
        let font = theme::semibold(theme::BODY);
        let line = ui.fonts_mut(|fonts| fonts.row_height(&font));
        let mut job = LayoutJob::default();
        job.append(&answer.state.text, 0.0, TextFormat::simple(font, t.text));
        if let Some(at) = &answer.state.since {
            job.append(
                &format!(" since {at}"),
                0.0,
                TextFormat::simple(theme::regular(theme::BODY), t.muted),
            );
        }
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = theme::ROW_GAP;
            ui.allocate_ui_with_layout(
                Vec2::new(theme::DOT_BOX.x, line),
                Layout::left_to_right(Align::Center),
                |ui| controls::dot(ui, answer.state.tone.tone().colour(t), true),
            );
            ui.add(Label::new(job).wrap());
        });
    }

    fn interval(ui: &mut Ui, answer: &PanelAnswer) -> Option<PanelGo> {
        let t = theme::tokens(ui.ctx());
        let popup_id = Id::unique("panel_interval_popup");
        let open = Popup::is_id_open(ui.ctx(), popup_id);
        let after = answer.after_hours.is_some();
        let active = answer
            .after_hours
            .as_ref()
            .map_or(answer.interval, |night| night.every);
        let label = answer.popover_interval_label();
        let tip = answer.interval_tip();
        let chevron = if open { Icon::Up } else { Icon::Down };
        let mut atoms = Atoms::default();
        if after {
            atoms.push_right(Icon::Moon.image(theme::ICON));
        }
        atoms.push_right(RichText::new(&label).color(t.text));
        atoms.push_right(chevron.image(theme::ARROW_ICON));
        let face = controls::pill_face(atoms, open, t)
            .min_size(egui::vec2(theme::NO_GAP, theme::HEAD_ROW));
        let response = ui
            .scope(|ui| {
                let spacing = ui.spacing_mut();
                spacing.icon_spacing = theme::NO_GAP;
                spacing.button_padding.x = theme::ROW_GAP;
                ui.add(face)
            })
            .inner;
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::ComboBox, true, "Check every");
            info.current_text_value = Some(label.clone());
            info
        });
        let response = widgets::tooltip(response, &tip);
        if !open && !response.clicked() {
            return None;
        }
        let picked = ButtonPopup::under(&response)
            .id(popup_id)
            .show(|ui| IntervalMenu::presets(ui, answer, active))
            .and_then(|shown| shown.inner)?;
        Some(PanelGo::Every {
            after,
            seconds: picked,
        })
    }

    fn status(ui: &mut Ui, answer: &PanelAnswer, spot: StateSpot, failed: Option<&str>) {
        let t = theme::tokens(ui.ctx());
        let own_line = spot == StateSpot::OwnLine;
        let line = (!answer.off
            && !answer.panel_line.is_empty()
            && answer.panel_line != "Nothing waits for you")
            .then_some(answer.panel_line.as_str());
        if answer.off || own_line || line.is_some() || failed.is_some() {
            let frame = Frame::new().inner_margin(Margin {
                left: theme::PANE_PAD,
                right: theme::PANE_PAD,
                top: theme::NO_MARGIN,
                bottom: theme::PAD_MARGIN,
            });
            frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                if own_line {
                    Self::state_on_its_own_line(ui, answer);
                }
                if answer.off {
                    ui.label(
                        RichText::new("Nothing is checked or reviewed until you power it on.")
                            .color(t.muted)
                            .font(theme::regular(theme::BADGE_TEXT)),
                    );
                } else if let Some(words) = line {
                    let tone = if answer.needs_you > 0 {
                        Tone::Amber
                    } else {
                        Tone::Muted
                    };
                    ui.label(RichText::new(words).color(tone.colour(t)));
                }
                if let Some(why) = failed {
                    ui.label(RichText::new(why).color(t.red));
                }
            });
        }
        ui.separator();
    }

    fn tiles(ui: &mut Ui, answer: &PanelAnswer, pick: &str) -> Option<PanelGo> {
        let count = u16::try_from(answer.tiles.len()).unwrap_or(u16::MAX);
        if count == 0 {
            return None;
        }
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        let frame =
            Frame::new().inner_margin(Margin::symmetric(theme::PANE_PAD, theme::PAD_MARGIN));
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            let gap = theme::SMALL_GAP;
            let width = (ui.available_width() - gap * f32::from(count - 1)) / f32::from(count);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for tile in &answer.tiles {
                    let picked = tile.id == pick;
                    let holds_some = tile.count > 0;
                    let sense = if holds_some {
                        Sense::click()
                    } else {
                        Sense::hover()
                    };
                    let (rect, response) = ui
                        .allocate_exact_size(Vec2::new(width, theme::HEAD_ROW + theme::ROW), sense);
                    response.widget_info(|| {
                        let name = format!("{}, {}", tile.name, tile.count);
                        WidgetInfo::selected(Role::Tab, holds_some, picked, name)
                    });
                    let tinted = picked && holds_some;
                    let fill = if tinted {
                        t.blue_wash
                    } else if holds_some && response.hovered() {
                        t.hover
                    } else {
                        t.bg
                    };
                    let edge = if tinted { t.blue } else { t.hair };
                    let width_px = if tinted { 1.5 } else { theme::KIT_STROKE };
                    ui.painter().rect(
                        rect,
                        theme::corner(),
                        fill,
                        Stroke::new(width_px, edge),
                        egui::StrokeKind::Inside,
                    );
                    let count_colour = if tinted && tile.id != "me" {
                        t.blue
                    } else {
                        Self::count_colour(tile, answer, t)
                    };
                    let pad = theme::SMALL_GAP;
                    ui.painter().text(
                        rect.left_top() + Vec2::new(pad, theme::TIGHT_GAP),
                        Align2::LEFT_TOP,
                        tile.count.to_string(),
                        theme::semibold(theme::HEADING),
                        count_colour,
                    );
                    let label = widgets::truncated(
                        ui,
                        &tile.name,
                        theme::regular(theme::BADGE_TEXT),
                        t.muted,
                        width - 2.0 * pad,
                    );
                    ui.painter().galley(
                        egui::pos2(
                            rect.left() + pad,
                            rect.bottom() - theme::TIGHT_GAP - label.size().y,
                        ),
                        label,
                        t.muted,
                    );
                    if response.clicked() {
                        go = Some(PanelGo::Pick(tile.id.clone()));
                    }
                    if holds_some {
                        response.on_hover_cursor(CursorIcon::PointingHand);
                    }
                }
            });
        });
        go
    }

    pub fn count_colour(tile: &PanelTile, answer: &PanelAnswer, t: &Palette) -> Color32 {
        match (tile.count, tile.id.as_str()) {
            (0, _) => t.muted,
            (_, "me") => t.amber,
            (_, "mine") if Self::findings(answer) => t.blue,
            _ => t.text,
        }
    }

    fn findings(answer: &PanelAnswer) -> bool {
        answer
            .tiles
            .iter()
            .filter(|tile| tile.id == "mine")
            .flat_map(|tile| &tile.rows)
            .any(|row| row.right.tone == crate::panel::PanelTone::Amber)
    }

    fn list(ui: &mut Ui, tile: &PanelTile) -> Option<PanelGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        if tile.rows.is_empty() {
            return None;
        }
        ui.horizontal(|ui| {
            ui.add_space(theme::PANE_PAD.into());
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
            response.widget_info(|| {
                let name = format!("{} more, in the window", tile.more);
                WidgetInfo::labeled(Role::Link, true, name)
            });
            ui.painter().text(
                rect.left_center() + Vec2::new(theme::PANE_PAD.into(), theme::NO_GAP),
                Align2::LEFT_CENTER,
                format!("+{} more", tile.more),
                theme::regular(theme::BODY),
                if response.hovered() { t.text } else { t.blue },
            );
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                go = Some(PanelGo::Pane(pane));
            }
        }
        go
    }

    fn pr_row(ui: &mut Ui, row: &PanelRow) -> Option<String> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let (rect, response) = Self::row(ui, theme::ROW);
        response.widget_info(|| {
            let name = format!(
                "{} #{} {}, {}",
                row.repo, row.number, row.title, row.right.text
            );
            WidgetInfo::labeled(Role::Link, true, name)
        });
        if response.hovered() {
            ui.painter().rect_filled(rect, 0.0, t.hover);
        }
        let pad = f32::from(theme::PANE_PAD);
        let small = theme::regular(theme::BADGE_TEXT);
        let room = rect.width() - 2.0 * pad;
        let right_ink = row.right.tone.tone().colour(t);
        let right = widgets::truncated(ui, &row.right.text, small, right_ink, room / 2.0);
        let right_x = rect.right() - pad - right.size().x;
        let repo_room = (room - right.size().x) / 2.0;
        let bold = theme::semibold(theme::BADGE_TEXT);
        let repo = widgets::truncated(ui, &row.repo, bold, t.muted, repo_room);
        let title_x = rect.left() + pad + repo.size().x + theme::SMALL_GAP;
        let title = widgets::truncated(
            ui,
            &row.title,
            theme::regular(theme::BODY),
            t.text,
            right_x - title_x - theme::SMALL_GAP,
        );
        let cut: Vec<&str> = [
            (&repo, &row.repo),
            (&title, &row.title),
            (&right, &row.right.text),
        ]
        .into_iter()
        .filter_map(|(drawn, whole)| drawn.elided.then_some(whole.as_str()))
        .collect();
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
        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        let response = if cut.is_empty() {
            response
        } else {
            response.on_hover_text(cut.join(" \u{b7} "))
        };
        response.clicked().then(|| row.url.clone())
    }

    fn switches(ui: &mut Ui, answer: &PanelAnswer) -> Option<PanelGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        Self::divider(ui);
        for one in &answer.switches {
            let mut on = one.on;
            let (title, detail) = one.label_parts();
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), theme::ROW),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.add_space(theme::PANE_PAD.into());
                    ui.spacing_mut().item_spacing.x = theme::NO_GAP;
                    ui.label(RichText::new(title).color(t.text));
                    if let Some(rest) = detail {
                        ui.label(RichText::new(rest).color(t.muted));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(theme::PANE_PAD.into());
                        if widgets::switch(ui, &mut on, one.accessible_name()).clicked() {
                            go = Some(PanelGo::Switch {
                                id: one.id.clone(),
                                on,
                            });
                        }
                    });
                },
            );
        }
        go
    }

    fn open_row(ui: &mut Ui) -> Option<PanelGo> {
        let t = theme::tokens(ui.ctx());
        let (rect, response) = Self::row(ui, theme::HEAD_ROW);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Open PR Watch"));
        let fill = if response.hovered() { t.hover } else { t.head };
        ui.painter().rect_filled(rect, 0.0, fill);
        let pad = f32::from(theme::PANE_PAD);
        let icon_rect = Rect::from_center_size(
            egui::pos2(rect.left() + pad + theme::ICON / 2.0, rect.center().y),
            Vec2::splat(theme::ICON),
        );
        Icon::AppWindow.paint(ui, icon_rect, t.text);
        ui.painter().text(
            egui::pos2(icon_rect.right() + theme::SMALL_GAP, rect.center().y),
            Align2::LEFT_CENTER,
            "Open PR Watch",
            theme::semibold(theme::BODY),
            t.text,
        );
        let arrow = Rect::from_center_size(
            egui::pos2(rect.right() - pad - theme::CARET / 2.0, rect.center().y),
            Vec2::splat(theme::CARET),
        );
        Icon::Right.paint(ui, arrow, t.muted);
        response
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
            .then_some(PanelGo::Pane(Pane::List))
    }

    fn menu_row(
        ui: &mut Ui,
        icon: Icon,
        icon_colour: Color32,
        shown: &str,
        accessible: &str,
        badge: Option<(&str, Tone)>,
    ) -> bool {
        let t = theme::tokens(ui.ctx());
        let (rect, response) = Self::row(ui, theme::ROW);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, accessible));
        if response.hovered() {
            ui.painter().rect_filled(rect, 0.0, t.hover);
        }
        let pad = f32::from(theme::PANE_PAD);
        let icon_rect = Rect::from_center_size(
            egui::pos2(rect.left() + pad + theme::ICON / 2.0, rect.center().y),
            Vec2::splat(theme::ICON),
        );
        icon.paint(ui, icon_rect, icon_colour);
        ui.painter().text(
            egui::pos2(icon_rect.right() + theme::SMALL_GAP, rect.center().y),
            Align2::LEFT_CENTER,
            shown,
            theme::regular(theme::BODY),
            t.text,
        );
        if let Some((text, tone)) = badge {
            let side = theme::KIT_BADGE_SIZE.y;
            let width = widgets::badge_width(ui, text).max(side);
            let badge_rect = Rect::from_min_size(
                egui::pos2(rect.right() - pad - width, rect.center().y - side / 2.0),
                Vec2::new(width, side),
            );
            widgets::badge(ui, badge_rect, text, tone);
        }
        response.on_hover_cursor(CursorIcon::PointingHand).clicked()
    }

    fn menu(ui: &mut Ui, answer: &PanelAnswer) -> Option<PanelGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        if !answer.off {
            Self::divider(ui);
        }
        if let Some(update) = &answer.update {
            ui.horizontal(|ui| {
                ui.add_space(theme::PANE_PAD.into());
                ui.label(RichText::new(&update.version).font(theme::semibold(theme::BODY)));
                ui.label(RichText::new("is out").color(t.muted));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(theme::PANE_PAD.into());
                    if widgets::link(ui, "Update", false).clicked() {
                        go = Some(PanelGo::Update);
                    }
                });
            });
            Self::divider(ui);
        }
        go = go.or(Self::open_row(ui));
        Self::divider(ui);
        let errors = answer.errors.open;
        let critical = answer.errors.worst.as_deref() == Some("critical");
        let errors_name: Cow<'static, str> = if errors > 0 {
            Cow::Owned(format!("Errors, {errors} open"))
        } else {
            Cow::Borrowed("Errors")
        };
        let errors_count = (errors > 0).then(|| errors.to_string());
        let errors_tone = if critical { Tone::Red } else { Tone::Amber };
        let errors_icon = if critical {
            t.red
        } else if errors > 0 {
            t.amber
        } else {
            t.muted
        };
        if Self::menu_row(
            ui,
            Icon::Warning,
            errors_icon,
            "Errors",
            &errors_name,
            errors_count.as_deref().map(|count| (count, errors_tone)),
        ) {
            go = Some(PanelGo::Pane(Pane::Errors));
        }
        if Self::menu_row(ui, Icon::Sessions, t.muted, "Sessions", "Sessions", None) {
            go = Some(PanelGo::Pane(Pane::Sessions));
        }
        if Self::menu_row(ui, Icon::Logs, t.muted, "Logs", "Logs", None) {
            go = Some(PanelGo::Pane(Pane::Logs));
        }
        Self::divider(ui);
        if Self::menu_row(ui, Icon::Gear, t.muted, "Settings…", "Settings…", None) {
            go = Some(PanelGo::Pane(Pane::Settings));
        }
        go
    }

    fn footer(ui: &mut Ui, answer: &PanelAnswer) -> Option<PanelGo> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.add_space(theme::ROW_GAP);
        ui.separator();
        let frame =
            Frame::new().inner_margin(Margin::symmetric(theme::PANE_PAD, theme::PAD_MARGIN));
        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                if answer.off {
                    let words = RichText::new("Power on")
                        .color(t.green)
                        .font(theme::semibold(theme::BODY));
                    let face =
                        controls::green_face((Icon::Power.image(theme::POWER_ICON), words), t)
                            .image_tint_follows_text_color(true);
                    if ui
                        .add(face)
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        go = Some(PanelGo::Power);
                    }
                } else if controls::danger_button(
                    ui,
                    Some(Icon::Power.image(theme::POWER_ICON)),
                    "Shut down",
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
                {
                    go = Some(PanelGo::Power);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if controls::box_button(ui, "Quit PR Watch")
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        go = Some(PanelGo::Quit);
                    }
                });
            });
        });
        go
    }

    fn ask(ui: &mut Ui, ask: PanelAsk, answer: &PanelAnswer) -> Option<PanelGo> {
        let t = theme::tokens(ui.ctx());
        let (title, sub) = ask.words(answer);
        ui.separator();
        ui.add_space(theme::SMALL_GAP);
        ui.horizontal(|ui| {
            ui.add_space(theme::PANE_PAD.into());
            ui.label(RichText::new(title).font(theme::semibold(theme::BODY)));
        });
        Frame::new()
            .inner_margin(Margin::symmetric(theme::PANE_PAD, theme::NO_MARGIN))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(sub)
                        .color(t.muted)
                        .font(theme::regular(theme::BADGE_TEXT)),
                );
            });
        ui.add_space(theme::SMALL_GAP);
        let mut go = None;
        for (words, press, danger) in ask.choices(answer) {
            let (rect, response) = Self::row(ui, theme::ROW);
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, words.as_str()));
            if response.hovered() {
                ui.painter()
                    .rect_filled(rect, 0.0, if danger { t.red_wash } else { t.hover });
            }
            ui.painter().text(
                rect.left_center() + Vec2::new(f32::from(theme::PANE_PAD), theme::NO_GAP),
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

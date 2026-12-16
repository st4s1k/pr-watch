use crate::pane::Pane;
use crate::panel::{PanelAnswer, PanelRow, PanelTile};
use crate::panelstate::{PanelAsk, PanelGo, PanelState};
use eframe::egui::{
    self, Align, Align2, Atoms, Color32, CursorIcon, Frame, Id, Layout, Margin, Popup,
    PopupCloseBehavior, Rect, Response, RichText, Role, Sense, Stroke, Ui, Vec2, WidgetInfo,
};
use prw_ui::controls;
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Palette, Tone};
use prw_ui::widgets;
use std::borrow::Cow;

pub struct PanelView;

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
                    let words = RichText::new("Check now")
                        .color(t.green)
                        .font(theme::semibold(theme::BODY));
                    let check = controls::green_face(words, t)
                        .min_size(egui::vec2(theme::NO_GAP, theme::HEAD_ROW));
                    if ui.add_enabled(!checking, check).clicked() {
                        go = Some(PanelGo::CheckNow);
                    }
                    if let Some(interval_go) = Self::interval(ui, answer) {
                        go = Some(interval_go);
                    }
                });
            });
        });
        go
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
        let label = answer.interval_label(active).into_owned();
        let tip = answer.interval_tip();
        let chevron = if open { Icon::Up } else { Icon::Down };
        let mut atoms = Atoms::default();
        if after {
            atoms.push_right(Icon::Moon.image(theme::ICON));
        }
        atoms.push_right(RichText::new(&label).color(t.text));
        atoms.push_right(chevron.image(theme::CARET));
        let face = controls::toggle_face(atoms, open, t).image_tint_follows_text_color(true);
        let response = ui.add(face);
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::ComboBox, true, "Check every");
            info.current_text_value = Some(label.clone());
            info
        });
        let response = widgets::tooltip(response, &tip);
        if !open && !response.clicked() {
            return None;
        }
        let ctx = ui.ctx().clone();
        let picked = Popup::from_toggle_button_response(&response)
            .id(popup_id)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .gap(f32::from(theme::RADIUS))
            .frame(
                Frame::popup(&ctx.global_style())
                    .fill(t.panel)
                    .stroke(Stroke::new(theme::KIT_STROKE, t.hair))
                    .inner_margin(theme::PAD_MARGIN),
            )
            .show(|ui| {
                let mut picked = None;
                for preset in &answer.presets {
                    if controls::menu_item_checked(ui, &preset.text, preset.seconds == active)
                        .clicked()
                    {
                        picked = Some(preset.seconds);
                    }
                }
                picked
            })
            .and_then(|shown| shown.inner)?;
        Some(PanelGo::Every {
            after,
            seconds: picked,
        })
    }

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
            } else if !answer.panel_line.is_empty() {
                let tone = if answer.needs_you > 0 {
                    Tone::Amber
                } else {
                    Tone::Muted
                };
                ui.label(RichText::new(&answer.panel_line).color(tone.colour(t)));
            }
            if let Some(why) = failed {
                ui.label(RichText::new(why).color(t.red));
            }
        });
        ui.separator();
    }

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
                    response.widget_info(|| {
                        let name = format!("{}, {}", tile.name, tile.count);
                        WidgetInfo::selected(Role::Tab, true, picked, name)
                    });
                    let tinted = picked && tile.count > 0;
                    let fill = if tinted {
                        t.selected
                    } else if response.hovered() {
                        t.hover
                    } else {
                        t.bg
                    };
                    let edge = if tinted { t.green_edge } else { t.hair };
                    ui.painter().rect(
                        rect,
                        theme::corner(),
                        fill,
                        Stroke::new(1.0, edge),
                        egui::StrokeKind::Inside,
                    );
                    let count_colour = Self::count_colour(tile, answer, t);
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

    pub fn count_colour(tile: &PanelTile, answer: &PanelAnswer, t: &Palette) -> Color32 {
        match (tile.count, tile.id.as_str()) {
            (0, _) => t.muted,
            (_, "me") => t.green,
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
            response.widget_info(|| {
                let name = format!("{} more, in the window", tile.more);
                WidgetInfo::labeled(Role::Link, true, name)
            });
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
        let cut = title.elided;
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
        let response = if cut {
            response.on_hover_text(row.title.as_str())
        } else {
            response
        };
        response.clicked().then(|| row.url.clone())
    }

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
        let errors_name: Cow<'static, str> = if errors > 0 {
            Cow::Owned(format!("Errors, {errors} open"))
        } else {
            Cow::Borrowed("Errors")
        };
        let rows = [
            ("Open PR Watch", None, Some(PanelGo::Pane(Pane::List))),
            ("Logs", None, Some(PanelGo::Pane(Pane::Logs))),
            (
                &*errors_name,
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

    fn ask(ui: &mut Ui, ask: PanelAsk, answer: &PanelAnswer) -> Option<PanelGo> {
        let t = theme::tokens(ui.ctx());
        let (title, sub) = ask.words(answer);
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
        let mut go = None;
        for (words, press, danger) in ask.choices(answer) {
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

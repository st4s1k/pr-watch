use crate::ask::Ask;
use crate::inplace::InPlace;
use crate::myprs::FoldPress;
use crate::pending::{Control, Listed, Pending};
use crate::prw::CardAction;
use crate::queue::{QueueMark, QueueRow, QueueToneUi, Way};
use crate::queuepress;
use crate::reviews::{HeldGo, HeldView};
use crate::running::{PrOf, Running};
use eframe::egui::{
    Align, CursorIcon, Layout, Pos2, Rect, Response, Role, Sense, Stroke, Ui, UiBuilder, Vec2,
    WidgetInfo,
};
use num_traits::ToPrimitive;
use prw_types::AskFor;
use prw_ui::icons::Icon;
use prw_ui::spin::Spin;
use prw_ui::theme;
use prw_ui::widgets;

pub struct QueueRowView<'a> {
    pub row: &'a QueueRow,
    pub pending: &'a Pending,
}

pub struct Painted {
    pub response: Response,
    pub card: Option<CardAction>,
    pub copy: Option<String>,
    pub ask: Option<Ask>,
    pub way: Option<Way>,
}

impl QueueRowView<'_> {
    fn presses_width(&self, ui: &Ui) -> f32 {
        let t = theme::tokens(ui.ctx());
        let drawn: Vec<String> = self
            .row
            .presses
            .iter()
            .flat_map(|press| self.press_texts(press))
            .collect();
        let words: f32 = drawn
            .iter()
            .map(|text| {
                let font = theme::regular(theme::BODY);
                let galley = ui.painter().layout_no_wrap(text.clone(), font, t.text);
                galley.size().x
            })
            .sum();
        words + drawn.len().saturating_sub(1).to_f32().unwrap_or_default() * theme::WIDE_GAP
    }

    fn press_texts(&self, press: &FoldPress) -> impl Iterator<Item = String> {
        let action = CardAction::Press {
            key: self.row.key.clone(),
            repo: self.row.repo.clone(),
            number: self.row.number,
            word: press.word.clone(),
            auto: false,
            ask: AskFor::Full,
        };
        let place = InPlace::listed(self.pending, &action, Listed::Queue);
        let said = place
            .words()
            .map_or_else(|| press.words.clone(), str::to_string);
        std::iter::once(said).chain(place.why().map(str::to_string))
    }

    fn line_one(
        &self,
        ui: &Ui,
        line_room: f32,
    ) -> (
        std::sync::Arc<eframe::egui::Galley>,
        Option<std::sync::Arc<eframe::egui::Galley>>,
        bool,
    ) {
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        if row.title.is_empty() {
            let what = ui.painter().layout(
                row.what.clone(),
                theme::semibold(theme::BODY),
                t.text,
                line_room,
            );
            return (what, None, false);
        }
        let what =
            ui.painter()
                .layout_no_wrap(row.what.clone(), theme::regular(theme::SMALL), t.muted);
        let min_title = 40.0;
        if line_room > what.size().x + theme::SMALL_GAP + min_title {
            let title_room = line_room - what.size().x - theme::SMALL_GAP;
            let title = widgets::truncated(
                ui,
                &row.title,
                theme::semibold(theme::BODY),
                t.text,
                title_room,
            );
            let cut = title.elided;
            (title, Some(what), cut)
        } else {
            let title = widgets::truncated(
                ui,
                &row.title,
                theme::semibold(theme::BODY),
                t.text,
                line_room,
            );
            let cut = title.elided;
            (title, None, cut)
        }
    }

    fn paint_text(
        &self,
        ui: &Ui,
        x: f32,
        top: f32,
        title_galley: std::sync::Arc<eframe::egui::Galley>,
        what_galley: Option<std::sync::Arc<eframe::egui::Galley>>,
        lines: Vec<std::sync::Arc<eframe::egui::Galley>>,
    ) -> f32 {
        let t = theme::tokens(ui.ctx());
        let line_one_height = title_galley.size().y;
        let title_width = title_galley.size().x;
        let mut at = top + line_one_height;
        ui.painter().galley(Pos2::new(x, top), title_galley, t.text);
        if let Some(what_galley) = what_galley {
            let wy = top + (line_one_height - what_galley.size().y) / 2.0;
            ui.painter().galley(
                Pos2::new(x + title_width + theme::SMALL_GAP, wy),
                what_galley,
                t.muted,
            );
        }
        for (n, line) in lines.into_iter().enumerate() {
            let next = at + line.size().y;
            let colour = if n == 0 {
                self.row.tone.tone().colour(t)
            } else {
                t.muted
            };
            ui.painter().galley(Pos2::new(x, at), line, colour);
            at = next;
        }
        at
    }

    pub fn show(&self, ui: &mut Ui) -> Painted {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let width = ui.available_width();
        let left = theme::PAD + theme::QUEUE_MARK + theme::SMALL_GAP;
        let room = width - left - theme::PAD;
        let presses = self.presses_width(ui);
        let moves = if row.moves.is_some() {
            2.0 * theme::ICON_BUTTON.x
        } else {
            0.0
        };
        let reach = if presses.max(moves) > 0.0 {
            presses.max(moves) + theme::WIDE_GAP
        } else {
            0.0
        };
        let line_room = (room - reach).max(0.0);
        let (title_galley, what_galley, title_cut) = self.line_one(ui, line_room);
        let small = |words: &str, colour| {
            ui.painter().layout(
                words.to_string(),
                theme::regular(theme::SMALL),
                colour,
                line_room,
            )
        };
        let mut lines = vec![small(&row.why, row.tone.tone().colour(t))];
        lines.extend(row.next.iter().map(|next| small(next, t.muted)));
        let lines_height: f32 = lines.iter().map(|galley| galley.size().y).sum();
        let held_height = if row.held.is_some() { theme::ROW } else { 0.0 };
        let line_one_height = title_galley.size().y;
        let height =
            (line_one_height + lines_height + held_height + 2.0 * theme::ROW_GAP).max(theme::ROW);
        let opens = row.opens.is_some();
        let sense = if opens {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), sense);
        let role = if opens { Role::Button } else { Role::Label };
        response.widget_info(|| WidgetInfo::labeled(role, true, row.label()));
        if opens && response.hovered() {
            ui.painter().rect_filled(rect, 0.0, t.hover);
        }
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        let top = rect.top() + theme::ROW_GAP;
        let first = Pos2::new(
            rect.left() + theme::PAD + theme::QUEUE_MARK / 2.0,
            top + line_one_height / 2.0,
        );
        self.mark(ui, first);
        let what_left_out = what_galley.is_none() && !row.title.is_empty();
        let x = rect.left() + left;
        let at = self.paint_text(ui, x, top, title_galley, what_galley, lines);
        let mut painted = Painted {
            response,
            card: None,
            copy: None,
            ask: None,
            way: None,
        };
        self.held(
            ui,
            Rect::from_min_size(Pos2::new(x, at), Vec2::new(room, held_height)),
            &mut painted,
        );
        let line_one = |wide: f32| {
            Rect::from_min_size(
                Pos2::new(rect.right() - theme::PAD - wide, first.y - theme::ROW / 2.0),
                Vec2::new(wide, theme::ROW),
            )
        };
        self.presses(ui, line_one(presses), &mut painted);
        let places = line_one(moves);
        self.places(ui, places, &mut painted);
        let cut_title = title_cut.then_some(row.title.as_str());
        let no_room = what_left_out.then_some(row.what.as_str());
        let hover: Vec<&str> = cut_title.into_iter().chain(no_room).collect();
        if !hover.is_empty() {
            painted.response = painted
                .response
                .on_hover_ui(|ui| hover.iter().for_each(|text| _ = ui.label(*text)));
        }
        if opens {
            painted.response = painted.response.on_hover_cursor(CursorIcon::PointingHand);
        }
        painted
    }

    fn mark(&self, ui: &mut Ui, at: Pos2) {
        let t = theme::tokens(ui.ctx());
        match self.row.mark {
            QueueMark::Place => {
                let galley = ui.painter().layout_no_wrap(
                    self.row.place.clone(),
                    theme::regular(theme::SMALL),
                    t.muted,
                );
                let top_left = at - galley.size() / 2.0;
                ui.painter().galley(top_left, galley, t.muted);
            }
            QueueMark::Running => {
                let size = Vec2::splat(theme::SPINNER_SMALL);
                Spin::paint(ui, Rect::from_center_size(at, size), t.blue);
            }
            QueueMark::Paused => {
                let size = Vec2::splat(theme::ICON);
                Icon::Pause.paint(ui, Rect::from_center_size(at, size), t.amber);
            }
        }
    }

    fn held(&self, ui: &mut Ui, strip: Rect, painted: &mut Painted) {
        let Some(held) = &self.row.held else { return };
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(strip)
                .layout(Layout::left_to_right(Align::Center))
                .id_salt(("queue-held", &self.row.key)),
        );
        child.spacing_mut().item_spacing.x = theme::WIDE_GAP;
        match HeldView::links(held, &mut child, self.pending, Listed::Queue) {
            Some(HeldGo::Copy(prompt)) => painted.copy = Some(prompt),
            Some(HeldGo::Mine(key)) => painted.card = Some(CardAction::HeldMine { key }),
            None => {}
        }
    }

    fn places(&self, ui: &mut Ui, strip: Rect, painted: &mut Painted) {
        let Some(moves) = &self.row.moves else { return };
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(strip)
                .layout(Layout::left_to_right(Align::Center))
                .id_salt(("queue-moves", &self.row.key)),
        );
        child.spacing_mut().item_spacing.x = theme::NO_GAP;
        child.interact(strip, child.scope_id().with("no-row-click"), Sense::click());
        let moving = Control::Queue("move".into());
        if InPlace::at(self.pending, moving, self.row.key.clone()).draw(&mut child) {
            return;
        }
        let free = !queuepress::ordering(self.pending);
        for (icon, name, way, allowed) in [
            (Icon::ArrowUp, "Move up", Way::Up, moves.up),
            (Icon::ArrowDown, "Move down", Way::Down, moves.down),
        ] {
            let pressed = child
                .add_enabled_ui(allowed && free, |ui| {
                    widgets::icon_button_tip(ui, icon, name, name, false).clicked()
                })
                .inner;
            if pressed {
                painted.way = Some(way);
            }
        }
    }

    fn presses(&self, ui: &mut Ui, strip: Rect, painted: &mut Painted) {
        let row = self.row;
        if row.presses.is_empty() {
            return;
        }
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(strip)
                .layout(Layout::left_to_right(Align::Center))
                .id_salt(("queue-presses", &row.key)),
        );
        child.spacing_mut().item_spacing.x = theme::WIDE_GAP;
        let on = PrOf {
            key: &row.key,
            repo: &row.repo,
            number: row.number,
            pending: self.pending,
            list: Listed::Queue,
        };
        painted.card = Running::press_line(&mut child, &on, &row.presses, &mut painted.ask);
    }
}

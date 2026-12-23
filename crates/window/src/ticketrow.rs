use crate::pending::Pending;
use crate::rowactions::{detail_button, RowAction};
use crate::ticketbranch::Kid;
use crate::ticketcolumns::Columns;
use crate::tickets::{OwnerLine, TicketRow};
use crate::ticketunder::TicketUnder;
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Galley, Layout, Pos2, Rect, Response, Role, Sense,
    TextWrapMode, Ui, UiBuilder, WidgetInfo,
};
use prw_ui::density::Density;
use prw_ui::parts::text_width;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme::{self, Palette};
use prw_ui::{controls, widgets};
use std::sync::Arc;

type Ink = fn(&Palette) -> Color32;

const STATUS: [(&str, Ink); 4] = [
    ("prog", |t| t.prwatch),
    ("rev", |t| t.violet),
    ("block", |t| t.red),
    ("done", |t| t.green),
];

const PRIORITY: [(&str, Ink); 3] = [
    ("highest", |t| t.red),
    ("high", |t| t.amber),
    ("medium", |t| t.text),
];

fn ink(table: &[(&str, Ink)], kind: &str, t: &Palette) -> Option<Color32> {
    table
        .iter()
        .find(|(name, _)| *name == kind)
        .map(|(_, ink)| ink(t))
}

pub fn status_ink(kind: &str, t: &Palette) -> Color32 {
    ink(&STATUS, kind, t).unwrap_or(t.muted)
}

#[derive(Clone, Copy, Default)]
pub struct RowFlags {
    pub open: bool,
    pub picked: bool,
    pub foot_shown: bool,
}

#[derive(Clone, Copy, Default)]
pub struct RowLook {
    pub columns: Columns,
    pub depth: u8,
    pub flags: RowFlags,
    pub stale: bool,
}

pub struct RowView<'a> {
    pub row: &'a TicketRow,
    pub look: RowLook,
    pub actions: &'a [RowAction<'a>],
    pub pending: &'a Pending,
}

pub struct Painted {
    pub response: Response,
    pub pressed: Option<usize>,
    pub detail: bool,
    pub sub_kids: Vec<Kid>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HeadShape {
    OneLine,
    ButtonsBelow,
    FactsBelow,
    BesideUnder,
}

impl HeadShape {
    fn high(self) -> f32 {
        match self {
            HeadShape::OneLine | HeadShape::BesideUnder => theme::TICKET_ROW,
            HeadShape::ButtonsBelow | HeadShape::FactsBelow => theme::TICKET_ROW + theme::ROW,
        }
    }
}

struct Head {
    pressed: Option<usize>,
    detail: bool,
    cut: bool,
    buttons_left: f32,
}

impl RowView<'_> {
    pub fn show(&self, ui: &mut Ui) -> Painted {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let indent = f32::from(self.look.depth) * theme::TREE_STEP;
        let room =
            ui.available_width() - theme::PAD * 2.0 - indent - theme::CARET - theme::TIGHT_GAP;
        let under: Vec<(TicketUnder<'_>, f32)> = TicketUnder::for_row(row, self.look.flags.open, t)
            .into_iter()
            .map(|line| {
                let high = line.high(ui, room);
                (line, high)
            })
            .collect();
        let key = self.key_galley(ui);
        let shape = self.head_shape(ui, key.size().x, under.first().map(|(line, _)| line), room);
        let head_high = shape.high();
        let high = head_high + under.iter().map(|(_, high)| high).sum::<f32>();
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), high), Sense::click());
        response.widget_info(|| {
            WidgetInfo::selected(Role::Button, true, self.look.flags.open, row.title.as_str())
        });
        let hovered = response.hovered() || theme::forced_hover(ui.ctx());
        if self.look.flags.picked {
            ui.painter()
                .add(prw_ui::widgets::picked_shape(t, rect, theme::NO_GAP));
        } else if hovered {
            ui.painter().rect_filled(rect, theme::NO_GAP, t.hover);
        }
        let caret = rect.left() + theme::PAD + indent;
        let left = caret + theme::CARET + theme::TIGHT_GAP;
        let first = rect.top() + theme::TICKET_ROW / 2.0;
        if row.opens() {
            widgets::caret(
                ui,
                Pos2::new(caret + theme::CARET / 2.0, first),
                self.look.flags.open,
            );
        }
        let head = match shape {
            HeadShape::OneLine => self.wide_head(ui, &key, rect, left, first, first),
            HeadShape::ButtonsBelow => {
                self.wide_head(ui, &key, rect, left, first, Self::second_line(rect))
            }
            HeadShape::FactsBelow | HeadShape::BesideUnder => {
                self.narrow_head(ui, &key, rect, left, first)
            }
        };
        let mut top = rect.top() + head_high;
        let mut sub_kids = Vec::with_capacity(under.len());
        let edge = rect.right() - theme::PAD;
        let mut right = if shape == HeadShape::BesideUnder {
            head.buttons_left
        } else {
            edge
        };
        for (line, high) in under {
            let cy = top + theme::SUB_ROW / 2.0;
            sub_kids.push(Kid::sub_line(rect, self.look.depth + 1, cy));
            line.paint(ui, left, right, cy, &row.key);
            right = edge;
            top += high;
        }
        let response = if head.cut {
            response.on_hover_text(row.title.as_str())
        } else {
            response
        };
        Painted {
            response,
            pressed: head.pressed,
            detail: head.detail,
            sub_kids,
        }
    }

    fn second_line(rect: Rect) -> f32 {
        rect.top() + theme::TICKET_ROW + theme::ROW / 2.0
    }

    fn head_shape(
        &self,
        ui: &Ui,
        key_w: f32,
        under: Option<&TicketUnder<'_>>,
        room: f32,
    ) -> HeadShape {
        if !Density::of(ui.available_width()).is_wide() {
            return if self.icons_fit_beside(ui, under, room) {
                HeadShape::BesideUnder
            } else {
                HeadShape::FactsBelow
            };
        }
        let title_room = room
            - theme::WIDE_GAP
            - key_w
            - theme::SMALL_GAP
            - self.buttons_width(ui)
            - self.look.columns.wide();
        if title_room >= theme::TICKET_TITLE_MIN || title_room >= self.title_width(ui) {
            HeadShape::OneLine
        } else {
            HeadShape::ButtonsBelow
        }
    }

    fn shows_status(&self) -> bool {
        !self.row.quiet.status && !self.row.status.is_empty()
    }

    fn shows_priority(&self) -> bool {
        !self.row.quiet.priority && !self.row.priority.is_empty()
    }

    fn shows_points(&self) -> bool {
        !self.row.points.is_empty()
    }

    fn icons_fit_beside(&self, ui: &Ui, line: Option<&TicketUnder<'_>>, room: f32) -> bool {
        if self.shows_status() || self.shows_points() || self.shows_priority() {
            return false;
        }
        let Some(line) = line.filter(|_| self.head_actions().all(|(_, action)| action.is_chat()))
        else {
            return false;
        };
        line.high(ui, room - self.buttons_width(ui) - theme::WIDE_GAP) <= theme::SUB_ROW
    }

    fn buttons_width(&self, ui: &Ui) -> f32 {
        self.head_actions()
            .map(|(_, action)| Self::gap_after(action) + action.width(ui))
            .sum::<f32>()
            + theme::ICON_BUTTON.x
    }

    fn gap_after(action: &RowAction<'_>) -> f32 {
        if action.is_chat() {
            theme::ICON_BAR_GAP
        } else {
            theme::WIDE_GAP
        }
    }

    fn head_actions(&self) -> impl DoubleEndedIterator<Item = (usize, &RowAction<'_>)> {
        self.actions
            .iter()
            .enumerate()
            .filter(|(_, action)| !self.look.flags.foot_shown || action.is_chat())
    }

    fn wide_head(
        &self,
        ui: &mut Ui,
        key: &Galley,
        rect: Rect,
        left: f32,
        cy: f32,
        buttons_cy: f32,
    ) -> Head {
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let calm = self.look.stale;
        let columns = self.look.columns;
        let mut right = rect.right() - theme::PAD;
        let mut column = |wide: f32| {
            if wide <= 0.0 {
                return None;
            }
            right -= wide;
            let spot = Rect::from_min_size(
                Pos2::new(right, cy - theme::ROW / 2.0),
                egui::vec2(wide, theme::ROW),
            );
            right -= theme::WIDE_GAP;
            Some(spot)
        };
        let priority = column(columns.priority);
        let points = column(columns.points);
        let status = column(columns.status);
        let tint = |colour: Color32| if calm { t.muted } else { colour };
        if let Some(spot) = priority.filter(|_| self.shows_priority()) {
            let colour = tint(ink(&PRIORITY, &row.ptone, t).unwrap_or(t.muted));
            Self::word(ui, spot, row.priority_mark(), colour);
            self.tip(ui, spot, "priority", &row.priority);
        }
        if let Some(spot) = points.filter(|_| self.shows_points()) {
            self.points(ui, spot);
        }
        if let Some(spot) = status.filter(|_| self.shows_status()) {
            let colour = tint(ink(&STATUS, &row.tone, t).unwrap_or(t.muted));
            widgets::status_in(ui, spot, &row.status, colour, calm || row.tone == "done");
        }
        let (pressed, detail, buttons_left) = self.buttons(ui, left, right, buttons_cy);
        let title_right = if buttons_cy > cy { right } else { buttons_left };
        let cut = self.key_and_title(ui, key, left, title_right, cy);
        Head {
            pressed,
            detail,
            cut,
            buttons_left,
        }
    }

    fn narrow_head(&self, ui: &mut Ui, key: &Galley, rect: Rect, left: f32, cy: f32) -> Head {
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let calm = self.look.stale;
        let right = (rect.right() - theme::PAD).max(left);
        let cut = self.key_and_title(ui, key, left, right, cy);
        let cy2 = Self::second_line(rect);
        let (pressed, detail, buttons_left) = self.buttons(ui, left, right, cy2);
        let meta_right = (buttons_left + theme::WIDE_GAP - theme::SMALL_GAP).max(left);
        let tint = |colour: Color32| if calm { t.muted } else { colour };
        let mut x = left;
        if self.shows_status() {
            let avail = (meta_right - x).max(0.0);
            let min_status = theme::STATUS_DOT_BOX + theme::STATUS_DOT_GAP + theme::SMALL_GAP;
            if avail > min_status {
                let full = widgets::status_width(ui, &row.status);
                let w = full.min(avail);
                let spot = Rect::from_min_size(
                    Pos2::new(x, cy2 - theme::ROW / 2.0),
                    egui::vec2(w, theme::ROW),
                );
                let colour = tint(ink(&STATUS, &row.tone, t).unwrap_or(t.muted));
                widgets::status_in(ui, spot, &row.status, colour, calm || row.tone == "done");
                if full > avail {
                    self.tip(ui, spot, "status", &row.status);
                }
                x += w + theme::SMALL_GAP;
            }
        }
        if self.shows_points() {
            let wide = SplitRow::label_w(ui, row.points_number());
            if x + wide <= meta_right {
                let spot = Rect::from_min_size(
                    Pos2::new(x, cy2 - theme::ROW / 2.0),
                    egui::vec2(wide, theme::ROW),
                );
                self.points(ui, spot);
                x += wide + theme::SMALL_GAP;
            }
        }
        if self.shows_priority() {
            let mark = row.priority_mark();
            let pw = SplitRow::label_w(ui, mark);
            if pw > 0.0 && x + pw <= meta_right {
                let spot = Rect::from_min_size(
                    Pos2::new(x, cy2 - theme::ROW / 2.0),
                    egui::vec2(pw, theme::ROW),
                );
                let colour = tint(ink(&PRIORITY, &row.ptone, t).unwrap_or(t.muted));
                Self::word(ui, spot, mark, colour);
                self.tip(ui, spot, "priority", &row.priority);
            }
        }
        Head {
            pressed,
            detail,
            cut,
            buttons_left,
        }
    }

    fn points(&self, ui: &Ui, spot: Rect) {
        ui.painter().text(
            spot.center(),
            Align2::CENTER_CENTER,
            self.row.points_number(),
            theme::regular(theme::BODY),
            theme::tokens(ui.ctx()).muted,
        );
        self.tip(ui, spot, "points", &self.row.points_tip());
    }

    fn key_galley(&self, ui: &Ui) -> Arc<Galley> {
        ui.painter().layout_no_wrap(
            format!("{} ↗", self.row.key),
            theme::regular(theme::BODY),
            theme::tokens(ui.ctx()).blue,
        )
    }

    fn title_width(&self, ui: &Ui) -> f32 {
        let (font, _) = self.title_look(theme::tokens(ui.ctx()));
        text_width(ui.ctx(), &self.row.title, font)
    }

    fn key_and_title(&self, ui: &mut Ui, key: &Galley, left: f32, right: f32, cy: f32) -> bool {
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let size = key.size();
        let avail = (right - left).max(0.0);
        let key_w = size.x.min(avail);
        let at = Rect::from_min_size(
            Pos2::new(left, cy - size.y / 2.0),
            egui::vec2(key_w, size.y),
        );
        if row.url.is_empty() {
            let galley =
                widgets::truncated(ui, key.text(), theme::regular(theme::BODY), t.blue, key_w);
            let painter = ui.painter_at(at.intersect(ui.clip_rect()));
            painter.galley(at.min, galley, t.blue);
        } else {
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(at)
                    .id_salt(("ticket-link", &row.key)),
            );
            child.set_clip_rect(at.intersect(ui.clip_rect()));
            child.style_mut().wrap_mode = Some(TextWrapMode::Extend);
            controls::web_link(&mut child, key.text(), &row.url);
        }
        let x = left + key_w + theme::SMALL_GAP;
        let (font, colour) = self.title_look(t);
        let title = widgets::truncated(ui, &row.title, font, colour, (right - x).max(0.0));
        let cut = title.elided;
        ui.painter()
            .galley(Pos2::new(x, cy - title.size().y / 2.0), title, colour);
        cut
    }

    fn word(ui: &Ui, spot: Rect, words: &str, colour: Color32) {
        let galley =
            ui.painter()
                .layout_no_wrap(words.to_owned(), theme::regular(theme::BODY), colour);
        let at = Pos2::new(spot.left(), spot.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, colour);
    }

    fn tip(&self, ui: &Ui, spot: Rect, what: &str, words: &str) {
        let response = ui.interact(
            spot,
            ui.make_persistent_id(("ticket-tip", &self.row.key, what)),
            Sense::hover(),
        );
        widgets::tooltip(response, words);
    }

    fn buttons(&self, ui: &mut Ui, left: f32, right: f32, cy: f32) -> (Option<usize>, bool, f32) {
        let half = theme::ICON_BUTTON.y / 2.0;
        let strip = Rect::from_min_max(
            Pos2::new(left.min(right), cy - half),
            Pos2::new(right, cy + half),
        );
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(strip)
                .layout(Layout::right_to_left(Align::Center))
                .id_salt(("ticket-actions", &self.row.key)),
        );
        child.set_clip_rect(strip.intersect(ui.clip_rect()));
        let mut pressed = None;
        let mut detail = false;
        let mut drew_detail = false;
        for (n, action) in self.head_actions().rev() {
            child.spacing_mut().item_spacing.x = Self::gap_after(action);
            if self.look.flags.foot_shown {
                child.allocate_space(theme::ICON_BUTTON);
            } else if action.show(&mut child, self.pending) {
                pressed = Some(n);
            }
            if action.is_chat() && !drew_detail {
                child.spacing_mut().item_spacing.x = theme::WIDE_GAP;
                detail = detail_button(&mut child, &self.row.key).clicked();
                drew_detail = true;
            }
        }
        if !drew_detail {
            detail = detail_button(&mut child, &self.row.key).clicked();
        }
        (pressed, detail, child.min_rect().left() - theme::WIDE_GAP)
    }

    fn title_look(&self, t: &Palette) -> (FontId, Color32) {
        let row = self.row;
        if row.theirs {
            (theme::regular(theme::BODY), t.faint)
        } else if row.tone == "done" || self.look.stale {
            (theme::regular(theme::BODY), t.muted)
        } else {
            (theme::semibold(theme::BODY), t.text)
        }
    }
}

pub struct PrRow<'a> {
    pub line: &'a OwnerLine,
    pub depth: u8,
    pub key: &'a str,
}

impl PrRow<'_> {
    pub fn show(&self, ui: &mut Ui) -> Rect {
        let t = theme::tokens(ui.ctx());
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), theme::SUB_ROW),
            Sense::hover(),
        );
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, self.line.text.as_str()));
        let left = rect.left() + theme::PAD + f32::from(self.depth) * theme::TREE_STEP;
        let right = rect.right() - theme::PAD;
        TicketUnder::owner(self.line, t).paint(ui, left, right, rect.center().y, self.key);
        rect
    }
}

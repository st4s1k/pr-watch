use crate::inplace::InPlace;
use crate::myprs::FoldPress;
use crate::pending::{Control, Pending};
use crate::prw::CardAction;
use crate::sessions::{SessionRow, SessionRowUi};
use eframe::egui::{
    Align, CursorIcon, Layout, Pos2, Rect, Response, Role, Sense, TextWrapMode, Ui, UiBuilder,
    Vec2, WidgetInfo,
};
use prw_ui::splitrow::SplitRow;
use prw_ui::theme;
use prw_ui::widgets;

#[derive(Clone, Copy, PartialEq, Eq)]
enum PressKind {
    End,
    Export,
    Stop,
    EndIt,
}

impl PressKind {
    const ORDER: [PressKind; 4] = [
        PressKind::End,
        PressKind::Export,
        PressKind::Stop,
        PressKind::EndIt,
    ];

    fn of(word: &str) -> Option<Self> {
        match word {
            "review-close" | "session-end" => Some(Self::End),
            "export" => Some(Self::Export),
            "review-stop" | "pr-stop" | "ticket-stop" => Some(Self::Stop),
            "end-rogue" => Some(Self::EndIt),
            _ => None,
        }
    }
}

struct Slot {
    kind: PressKind,
    width: f32,
}

struct PressSpot {
    at: usize,
    rect: Rect,
}

struct RefusedSpot<'a> {
    why: &'a str,
    rect: Rect,
}

struct RowPlan<'a> {
    presses: Vec<PressSpot>,
    side: Align,
    refused: Vec<RefusedSpot<'a>>,
    names_right: f32,
    bottom: f32,
}

#[derive(Default)]
pub struct Slots {
    items: Vec<Slot>,
    ran_w: f32,
}

#[derive(PartialEq, Eq)]
struct PressLabel<'a> {
    words: &'a str,
    word: &'a str,
}

impl Slots {
    pub fn of(ui: &Ui, rows: &[SessionRow], now: i64) -> Self {
        let mut items = Vec::new();
        let mut seen: Vec<PressLabel<'_>> = Vec::new();
        for kind in PressKind::ORDER {
            seen.clear();
            let mut width = 0.0_f32;
            for press in rows
                .iter()
                .flat_map(|row| row.presses.iter())
                .filter(|press| PressKind::of(&press.word) == Some(kind))
            {
                let label = PressLabel {
                    words: &press.words,
                    word: &press.word,
                };
                if seen.contains(&label) {
                    continue;
                }
                seen.push(label);
                let press_w = Self::press_width(ui, press);
                width = width.max(press_w);
            }
            if width > 0.0 {
                items.push(Slot { kind, width });
            }
        }
        let t = theme::tokens(ui.ctx());
        let ran_w = rows
            .iter()
            .map(|row| row.ran(now))
            .max_by_key(String::len)
            .map_or(0.0, |text| {
                ui.painter()
                    .layout_no_wrap(text, theme::regular(theme::SMALL), t.muted)
                    .size()
                    .x
            });
        Self { items, ran_w }
    }

    fn press_width(ui: &Ui, press: &FoldPress) -> f32 {
        let sent = CardAction::pressing(&press.word);
        SplitRow::link_w(ui, &press.words, false).max(SplitRow::link_w(ui, sent, false))
    }

    fn width(&self) -> f32 {
        self.items
            .iter()
            .map(|slot| slot.width + theme::WIDE_GAP)
            .sum()
    }

    fn fit_beside(&self, room: f32) -> bool {
        self.items.is_empty() || room - self.width() >= theme::KIT_INLINE_WIDTH
    }

    fn has(&self, word: &str) -> bool {
        PressKind::of(word).is_some_and(|kind| self.items.iter().any(|slot| slot.kind == kind))
    }
}

pub struct SessionRowView<'a> {
    pub row: &'a SessionRow,
    pub now: i64,
    pub pending: &'a Pending,
    pub slots: &'a Slots,
}

pub struct Painted {
    pub response: Response,
    pub pressed: Option<usize>,
}

impl SessionRowView<'_> {
    pub fn show(&self, ui: &mut Ui) -> Painted {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let width = ui.available_width();
        let opens = self.row.opens();
        let sense = if opens {
            Sense::click()
        } else {
            Sense::hover()
        };
        let line_h = ui
            .text_style_height(&eframe::egui::TextStyle::Body)
            .max(theme::ROW);
        let mut under = self.row.under_name();
        let state = under.next().unwrap_or_default();
        let mut rest = String::new();
        for part in under {
            if !rest.is_empty() {
                rest.push_str(" \u{b7} ");
            }
            rest.push_str(part);
        }
        let text_left = theme::PAD + theme::ICON_BOX + theme::SMALL_GAP;
        let ran = ui.painter().layout_no_wrap(
            self.row.ran(self.now),
            theme::regular(theme::SMALL),
            t.muted,
        );
        let ran_w = self.slots.ran_w.max(ran.size().x);
        let strip_w = (width - theme::PAD - ran_w - theme::WIDE_GAP - text_left).max(0.0);
        let words_h = if rest.is_empty() {
            line_h
        } else {
            2.0 * line_h
        };
        let strip = Rect::from_min_size(Pos2::ZERO, Vec2::new(strip_w, line_h));
        let under = Rect::from_min_size(
            Pos2::new(0.0, words_h),
            Vec2::new(width - theme::PAD - text_left, line_h),
        );
        let places = self.places();
        let plan = self.plan(ui, strip, under, &places);
        let height = plan.bottom + 2.0 * theme::ROW_PAD;
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), sense);
        let role = if opens { Role::Button } else { Role::Label };
        response.widget_info(|| WidgetInfo::labeled(role, true, self.row.label()));
        if opens && response.hovered() {
            ui.painter().rect_filled(rect, theme::corner(), t.hover);
        }
        let first = rect.top() + theme::ROW_PAD + line_h / 2.0;
        let second = first + line_h;
        widgets::dot(
            ui,
            Pos2::new(rect.left() + theme::PAD + theme::ICON_BOX / 2.0, first),
            self.row.tone().colour(t),
        );
        ui.painter().galley(
            Pos2::new(
                rect.right() - theme::PAD - ran.size().x,
                first - ran.size().y / 2.0,
            ),
            ran,
            t.muted,
        );
        let top = Pos2::new(rect.left() + text_left, rect.top() + theme::ROW_PAD);
        let pressed = self.presses(ui, &plan, &places, top.to_vec2());
        self.refusals(ui, &plan, top.to_vec2());
        let names_right = top.x + plan.names_right;
        let (name_cut, state_cut, line_cut) =
            self.paint_lines(ui, rect, [first, second], names_right, state, &rest);
        let response = Self::row_hover(
            response,
            opens,
            [
                (name_cut, self.row.name.as_str()),
                (state_cut, state),
                (line_cut, rest.as_str()),
            ],
        );
        Painted { response, pressed }
    }

    fn paint_lines(
        &self,
        ui: &Ui,
        rect: Rect,
        y: [f32; 2],
        names_right: f32,
        state: &str,
        rest: &str,
    ) -> (bool, bool, bool) {
        let t = theme::tokens(ui.ctx());
        let left = rect.left() + theme::PAD + theme::ICON_BOX + theme::SMALL_GAP;
        let right = rect.right() - theme::PAD;
        let [first, second] = y;
        let room = (names_right - left).max(0.0);
        let name = widgets::truncated(
            ui,
            &self.row.name,
            theme::semibold(theme::BODY),
            t.text,
            room,
        );
        let name_cut = name.elided;
        let state_left = left + name.size().x + theme::SMALL_GAP;
        ui.painter()
            .galley(Pos2::new(left, first - name.size().y / 2.0), name, t.text);
        let state_elided = if !name_cut && !state.is_empty() {
            let state_galley = widgets::truncated(
                ui,
                state,
                theme::regular(theme::SMALL),
                t.muted,
                (names_right - state_left).max(0.0),
            );
            let elided = state_galley.elided;
            ui.painter().galley(
                Pos2::new(state_left, first - state_galley.size().y / 2.0),
                state_galley,
                t.muted,
            );
            elided
        } else {
            false
        };
        let state_cut = !state.is_empty() && (name_cut || state_elided);
        let line_cut = if rest.is_empty() {
            false
        } else {
            let line = widgets::truncated(
                ui,
                rest,
                theme::regular(theme::SMALL),
                t.muted,
                (right - left).max(0.0),
            );
            let elided = line.elided;
            ui.painter()
                .galley(Pos2::new(left, second - line.size().y / 2.0), line, t.muted);
            elided
        };
        (name_cut, state_cut, line_cut)
    }

    fn row_hover(response: Response, opens: bool, cuts: [(bool, &str); 3]) -> Response {
        let response = if opens {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        };
        let cut: Vec<&str> = cuts
            .into_iter()
            .filter_map(|(cut, words)| cut.then_some(words))
            .collect();
        if cut.is_empty() {
            response
        } else {
            widgets::tooltip(response, &cut.join("\n"))
        }
    }

    fn places(&self) -> Vec<InPlace<'_>> {
        self.row
            .presses
            .iter()
            .map(|press| {
                let control = Control::Session(press.word.clone());
                InPlace::at(self.pending, control, self.row.id.as_str())
            })
            .collect()
    }

    fn plan<'p>(&self, ui: &Ui, strip: Rect, under: Rect, places: &[InPlace<'p>]) -> RowPlan<'p> {
        let beside = self.slots.fit_beside(strip.width());
        let mut plan = if beside {
            RowPlan {
                presses: self.beside(strip),
                side: Align::Max,
                refused: Vec::new(),
                names_right: strip.right() - self.slots.width(),
                bottom: under.top(),
            }
        } else {
            let presses = self.below(ui, under);
            let bottom = presses
                .last()
                .map_or(under.top(), |spot| spot.rect.bottom());
            RowPlan {
                presses,
                side: Align::Min,
                refused: Vec::new(),
                names_right: strip.right(),
                bottom,
            }
        };
        let reasons = self.reasons(places);
        let taken: f32 = reasons
            .iter()
            .map(|why| SplitRow::label_w(ui, *why).ceil() + theme::WIDE_GAP)
            .sum();
        let name_w = plan.names_right - taken;
        let fits = beside && name_w >= theme::KIT_CUT_WIDTH;
        for why in reasons {
            let rect = if fits {
                let left = plan.names_right - SplitRow::label_w(ui, why).ceil();
                let rect = strip.with_max_x(plan.names_right).with_min_x(left);
                plan.names_right = left - theme::WIDE_GAP;
                rect
            } else {
                let rect = under.translate(Vec2::new(0.0, plan.bottom - under.top()));
                plan.bottom = rect.bottom();
                rect
            };
            plan.refused.push(RefusedSpot { why, rect });
        }
        plan
    }

    fn beside(&self, strip: Rect) -> Vec<PressSpot> {
        let mut spots = Vec::new();
        let mut right = strip.right();
        for slot in self.slots.items.iter().rev() {
            let rect = strip.with_max_x(right).with_min_x(right - slot.width);
            let press = self
                .row
                .presses
                .iter()
                .position(|press| PressKind::of(&press.word) == Some(slot.kind));
            spots.extend(press.map(|at| PressSpot { at, rect }));
            right = rect.left() - theme::WIDE_GAP;
        }
        spots
    }

    fn below(&self, ui: &Ui, first: Rect) -> Vec<PressSpot> {
        let mut spots = Vec::new();
        let mut line = first;
        for (at, press) in self.row.presses.iter().enumerate() {
            if !self.slots.has(&press.word) {
                continue;
            }
            let press_w = Slots::press_width(ui, press);
            if line.left() > first.left() && press_w > line.width() {
                line = first.translate(Vec2::new(0.0, line.bottom() - first.top()));
            }
            let rect = line.with_max_x((line.left() + press_w).min(line.right()));
            line = line.with_min_x(rect.right() + theme::WIDE_GAP);
            spots.push(PressSpot { at, rect });
        }
        spots
    }

    fn presses(
        &self,
        ui: &mut Ui,
        plan: &RowPlan<'_>,
        places: &[InPlace<'_>],
        corner: Vec2,
    ) -> Option<usize> {
        let mut pressed = None;
        for PressSpot { at, rect } in &plan.presses {
            let press = &self.row.presses[*at];
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(rect.translate(corner))
                    .layout(Self::from_side(plan.side))
                    .id_salt(("session-press", &self.row.id, at)),
            );
            if places[*at].draw(&mut child) {
                continue;
            }
            let response = match press.ask {
                Some(_) => widgets::stop_link(&mut child, &press.words),
                None => widgets::link(&mut child, &press.words, false),
            };
            if widgets::tooltip(response, &press.tip).clicked() {
                pressed = Some(*at);
            }
        }
        pressed
    }

    fn reasons<'p>(&self, places: &[InPlace<'p>]) -> Vec<&'p str> {
        self.row
            .presses
            .iter()
            .zip(places)
            .filter(|(press, _)| self.slots.has(&press.word))
            .filter_map(|(_, place)| place.why())
            .collect()
    }

    fn refusals(&self, ui: &mut Ui, plan: &RowPlan<'_>, corner: Vec2) {
        for (n, RefusedSpot { why, rect }) in plan.refused.iter().enumerate() {
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(rect.translate(corner))
                    .layout(Self::from_side(Align::Min))
                    .id_salt(("session-press-refused", &self.row.id, n)),
            );
            child.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
            widgets::refused(&mut child, why);
        }
    }

    fn from_side(side: Align) -> Layout {
        match side {
            Align::Max => Layout::right_to_left(Align::Center),
            Align::Min | Align::Center => Layout::left_to_right(Align::Center),
        }
    }
}

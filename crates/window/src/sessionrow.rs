use crate::inplace::InPlace;
use crate::pending::Pending;
use crate::prw::CardAction;
use crate::sessions::{SessionRow, SessionRowUi};
use eframe::egui::{
    Align, CursorIcon, Layout, Pos2, Rect, Response, Role, Sense, Ui, UiBuilder, Vec2, WidgetInfo,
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
                let press_w = SplitRow::link_w(ui, &press.words, false).max(SplitRow::link_w(
                    ui,
                    CardAction::pressing(&press.word),
                    false,
                ));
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

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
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
        let has_second = !rest.is_empty();
        let height = if has_second {
            2.0 * line_h + 2.0 * theme::ROW_PAD
        } else {
            line_h + 2.0 * theme::ROW_PAD
        };
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), sense);
        let role = if opens { Role::Button } else { Role::Label };
        response.widget_info(|| WidgetInfo::labeled(role, true, self.row.label()));
        if opens && response.hovered() {
            ui.painter().rect_filled(rect, theme::corner(), t.hover);
        }
        let first = rect.top() + theme::ROW_PAD + line_h / 2.0;
        let second = first + line_h;
        let left = rect.left() + theme::PAD + theme::ICON_BOX + theme::SMALL_GAP;
        widgets::dot(
            ui,
            Pos2::new(rect.left() + theme::PAD + theme::ICON_BOX / 2.0, first),
            self.row.tone().colour(t),
        );
        let ran = ui.painter().layout_no_wrap(
            self.row.ran(self.now),
            theme::regular(theme::SMALL),
            t.muted,
        );
        let ran_left = rect.right() - theme::PAD - ran.size().x;
        let strip_right = if self.slots.ran_w > 0.0 {
            rect.right() - theme::PAD - self.slots.ran_w - theme::WIDE_GAP
        } else {
            ran_left - theme::WIDE_GAP
        };
        ui.painter().galley(
            Pos2::new(ran_left, first - ran.size().y / 2.0),
            ran,
            t.muted,
        );
        let strip = Rect::from_min_max(
            Pos2::new(left, rect.top() + theme::ROW_PAD),
            Pos2::new(strip_right.max(left), rect.top() + theme::ROW_PAD + line_h),
        );
        let (pressed, presses_left) = self.presses(ui, strip);
        let (name_cut, state_cut, line_cut) =
            self.paint_lines(ui, rect, [first, second], presses_left, state, &rest);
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
        presses_left: f32,
        state: &str,
        rest: &str,
    ) -> (bool, bool, bool) {
        let t = theme::tokens(ui.ctx());
        let left = rect.left() + theme::PAD + theme::ICON_BOX + theme::SMALL_GAP;
        let right = rect.right() - theme::PAD;
        let [first, second] = y;
        let room = (presses_left - theme::WIDE_GAP - left).max(0.0);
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
                (presses_left - theme::WIDE_GAP - state_left).max(0.0),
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

    fn presses(&self, ui: &mut Ui, strip: Rect) -> (Option<usize>, f32) {
        if self.slots.is_empty() {
            return (None, strip.right());
        }
        let mut pressed = None;
        let mut cursor = strip.right();
        let mut slots_left = strip.right();
        let mut reasons: Vec<String> = Vec::new();
        for slot in self.slots.items.iter().rev() {
            if cursor <= strip.left() {
                break;
            }
            let right = cursor;
            let left = (right - slot.width).max(strip.left());
            slots_left = left;
            let slot_rect = Rect::from_min_max(
                Pos2::new(left, strip.top()),
                Pos2::new(right, strip.bottom()),
            );
            if let Some((n, press)) = self
                .row
                .presses
                .iter()
                .enumerate()
                .find(|(_, p)| PressKind::of(&p.word) == Some(slot.kind))
            {
                let mut child = ui.new_child(
                    UiBuilder::new()
                        .max_rect(slot_rect)
                        .layout(Layout::right_to_left(Align::Center))
                        .id_salt(("session-press", &self.row.id, n)),
                );
                let place = InPlace::of(self.pending, &self.row.action(press));
                if !place.draw(&mut child) {
                    let response = match press.ask {
                        Some(_) => widgets::stop_link(&mut child, &press.words),
                        None => widgets::link(&mut child, &press.words, false),
                    };
                    if widgets::tooltip(response, &press.tip).clicked() {
                        pressed = Some(n);
                    }
                }
                if let Some(why) = place.why() {
                    reasons.push(why.to_string());
                }
            }
            cursor = left - theme::WIDE_GAP;
        }
        if reasons.is_empty() || slots_left <= strip.left() + theme::WIDE_GAP {
            return (pressed, slots_left);
        }
        let reason_strip = Rect::from_min_max(
            strip.left_top(),
            Pos2::new(slots_left - theme::WIDE_GAP, strip.bottom()),
        );
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(reason_strip)
                .layout(Layout::right_to_left(Align::Center))
                .id_salt(("session-press-reasons", &self.row.id)),
        );
        child.spacing_mut().item_spacing.x = theme::WIDE_GAP;
        for why in reasons {
            widgets::refused(&mut child, &why);
        }
        (pressed, child.min_rect().left())
    }
}

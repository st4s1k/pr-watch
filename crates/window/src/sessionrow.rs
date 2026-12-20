use crate::inplace::InPlace;
use crate::pending::Pending;
use crate::sessions::{SessionRow, SessionRowUi};
use eframe::egui::{
    Align, CursorIcon, Layout, Pos2, Rect, Response, Role, Sense, Ui, UiBuilder, Vec2, WidgetInfo,
};
use prw_ui::theme;
use prw_ui::widgets;

pub struct SessionRowView<'a> {
    pub row: &'a SessionRow,
    pub now: i64,
    pub pending: &'a Pending,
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
        let height = (2.0 * line_h + 2.0 * theme::ROW_PAD).max(theme::CARD_ROW);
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
        ui.painter().galley(
            Pos2::new(ran_left, first - ran.size().y / 2.0),
            ran,
            t.muted,
        );
        let strip = Rect::from_min_max(
            Pos2::new(left, rect.top() + theme::ROW_PAD),
            Pos2::new(
                (ran_left - theme::WIDE_GAP).max(left),
                rect.top() + theme::ROW_PAD + line_h,
            ),
        );
        let (pressed, presses_left) = self.presses(ui, strip);
        let mut under = self.row.under_name();
        let state = under.next().unwrap_or_default();
        let rest = under.collect::<Vec<_>>().join(" · ");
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
        let line = widgets::truncated(
            ui,
            &rest,
            theme::regular(theme::SMALL),
            t.muted,
            rect.right() - theme::PAD - left,
        );
        let line_cut = line.elided;
        ui.painter()
            .galley(Pos2::new(left, second - line.size().y / 2.0), line, t.muted);
        let response = if opens {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        };
        let cut: Vec<&str> = [
            (name_cut, self.row.name.as_str()),
            (state_cut, state),
            (line_cut, rest.as_str()),
        ]
        .into_iter()
        .filter_map(|(cut, words)| cut.then_some(words))
        .collect();
        let response = if cut.is_empty() {
            response
        } else {
            widgets::tooltip(response, &cut.join("\n"))
        };
        Painted { response, pressed }
    }

    fn presses(&self, ui: &mut Ui, strip: Rect) -> (Option<usize>, f32) {
        if self.row.presses.is_empty() {
            return (None, strip.right());
        }
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(strip)
                .layout(Layout::right_to_left(Align::Center))
                .id_salt(("session-presses", &self.row.id)),
        );
        child.spacing_mut().item_spacing.x = theme::WIDE_GAP;
        let mut pressed = None;
        for (n, press) in self.row.presses.iter().enumerate().rev() {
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
            place.reason(&mut child);
        }
        (pressed, child.min_rect().left())
    }
}

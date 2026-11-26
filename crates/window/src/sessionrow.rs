// A session's row in the Sessions pane: a dot in the tone `prw` gave it, its name, how long it ran at the right, and under
// them what it is now, what it says it does and what its watch says, and last the presses `prw` offers on it (Stop, End
// session, Export, End it). Painted by hand, as the log rows are. A row that opens answers hover and click; a session of
// yours is not PR Watch's to show, so its row only reads. A press is a child of its own, so it is no click on the row.
use crate::inplace::InPlace;
use crate::pending::Pending;
use crate::sessions::SessionRow;
use eframe::egui::{
    Align, CursorIcon, Layout, Pos2, Rect, Response, Role, Sense, Ui, UiBuilder, Vec2, WidgetInfo,
};
use prw_ui::theme;
use prw_ui::widgets;

/// One row of the list, with `now` to say how long it ran.
pub struct SessionRowView<'a> {
    pub row: &'a SessionRow,
    pub now: i64,
    pub pending: &'a Pending,
}

/// What painting a row gave.
pub struct Painted {
    /// The row's click, when it opens: not a click on one of its presses.
    pub response: Response,
    /// The press clicked, by its place in the row's `presses`.
    pub pressed: Option<usize>,
}

impl SessionRowView<'_> {
    /// Draws the row across the free width and gives its response (a click when it opens) and the press clicked.
    pub fn show(&self, ui: &mut Ui) -> Painted {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let width = ui.available_width();
        let room = width - 2.0 * theme::PAD - theme::ICON_BOX - theme::SMALL_GAP;
        let ran = ui.painter().layout_no_wrap(
            self.row.ran(self.now),
            theme::regular(theme::SMALL),
            t.muted,
        );
        let name = ui.painter().layout(
            self.row.name.clone(),
            theme::semibold(theme::BODY),
            t.text,
            room - ran.size().x - theme::SMALL_GAP,
        );
        let lines: Vec<_> = self
            .row
            .under_name()
            .map(|line| {
                ui.painter().layout(
                    line.to_string(),
                    theme::regular(theme::SMALL),
                    t.muted,
                    room,
                )
            })
            .collect();
        let lines_height: f32 = lines.iter().map(|galley| galley.size().y).sum();
        let presses_height = if self.row.presses.is_empty() {
            0.0
        } else {
            theme::ROW
        };
        let height =
            (name.size().y + lines_height + presses_height + 2.0 * theme::ROW_GAP).max(theme::ROW);
        let opens = self.row.opens();
        let sense = if opens {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), sense);
        let role = if opens { Role::Button } else { Role::Label };
        response.widget_info(|| WidgetInfo::labeled(role, true, self.row.label()));
        if opens && response.hovered() {
            ui.painter().rect_filled(rect, theme::corner(), t.hover);
        }
        let top = rect.top() + theme::ROW_GAP;
        let left = rect.left() + theme::PAD + theme::ICON_BOX + theme::SMALL_GAP;
        let dot = Pos2::new(
            rect.left() + theme::PAD + theme::ICON_BOX / 2.0,
            top + name.size().y / 2.0,
        );
        widgets::dot(ui, dot, self.row.tone().colour(t));
        let ran_at = Pos2::new(rect.right() - theme::PAD - ran.size().x, top);
        ui.painter().galley(ran_at, ran, t.muted);
        let mut at = top + name.size().y;
        ui.painter().galley(Pos2::new(left, top), name, t.text);
        for line in lines {
            let next = at + line.size().y;
            ui.painter().galley(Pos2::new(left, at), line, t.muted);
            at = next;
        }
        let strip = Rect::from_min_size(Pos2::new(left, at), Vec2::new(room, presses_height));
        let pressed = self.presses(ui, strip);
        let response = if opens {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        };
        Painted { response, pressed }
    }

    /// The presses in a line of their own at the foot of the row, each a link: a red word for one that asks first. The one
    /// clicked is Some.
    fn presses(&self, ui: &mut Ui, strip: Rect) -> Option<usize> {
        if self.row.presses.is_empty() {
            return None;
        }
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(strip)
                .layout(Layout::left_to_right(Align::Center))
                .id_salt(("session-presses", &self.row.id)),
        );
        child.spacing_mut().item_spacing.x = theme::WIDE_GAP;
        let mut pressed = None;
        for (n, press) in self.row.presses.iter().enumerate() {
            let place = InPlace::of(self.pending, &self.row.action(press));
            if !place.draw(&mut child) {
                let response = match press.ask {
                    Some(_) => widgets::stop_link(&mut child, &press.words),
                    None => widgets::link(&mut child, &press.words, false),
                };
                if response.on_hover_text(&press.tip).clicked() {
                    pressed = Some(n);
                }
            }
            place.reason(&mut child);
        }
        pressed
    }
}

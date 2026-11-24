// A row of the Review queue, painted by hand as a Sessions row is: its mark in one column (its place in line, a spinner while
// its review runs, two bars while a Pause holds it), what it is, why it waits in the colour of its tone, the later jobs of the
// same PR muted, the two links for a pass a limit holds, and the presses `prw` gives a review that runs at the right of the
// first line. A row with a card answers hover and click; a pass `prw` names with no card only reads. A press is a child of its
// own, so it is no click on the row.
use crate::ask::Ask;
use crate::prw::CardAction;
use crate::queue::{QueueMark, QueueRow, Reorder};
use crate::reviews::HeldGo;
use crate::running::{PrOf, Running};
use eframe::egui::{
    Align, CursorIcon, Layout, Pos2, Rect, Response, Role, Sense, Stroke, Ui, UiBuilder, Vec2,
    WidgetInfo,
};
use prw_ui::icons::Icon;
use prw_ui::spin::Spin;
use prw_ui::theme;
use prw_ui::widgets;

/// One row of a queue.
pub struct QueueRowView<'a> {
    pub row: &'a QueueRow,
}

/// What painting a row gave.
pub struct Painted {
    /// The row's click, when it has a card to open: not a click on one of its presses or links.
    pub response: Response,
    /// A press sent at once, or a link of a held pass.
    pub card: Option<CardAction>,
    pub copy: Option<String>,
    /// The question a press asks first (Stop).
    pub ask: Option<Ask>,
    /// Your own order after a Move up or a Move down.
    pub reorder: Option<Reorder>,
}

impl QueueRowView<'_> {
    /// How wide the presses stand: their words and the gaps between them, as they draw.
    fn presses_width(&self, ui: &Ui) -> f32 {
        let t = theme::tokens(ui.ctx());
        let words: Vec<f32> = self
            .row
            .presses
            .iter()
            .map(|press| {
                let font = theme::regular(theme::BODY);
                let galley = ui
                    .painter()
                    .layout_no_wrap(press.words.clone(), font, t.text);
                galley.size().x
            })
            .collect();
        let gaps = words.len().saturating_sub(1) as f32 * theme::WIDE_GAP;
        words.iter().sum::<f32>() + gaps
    }

    /// Draws the row across the free width and gives its response and what was pressed in it.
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
        let what = ui.painter().layout(
            row.what.clone(),
            theme::semibold(theme::BODY),
            t.text,
            room - reach,
        );
        let small = |words: &str, colour| {
            ui.painter().layout(
                words.to_string(),
                theme::regular(theme::SMALL),
                colour,
                room,
            )
        };
        let mut lines = vec![small(&row.why, row.tone.tone().colour(t))];
        lines.extend(row.next.iter().map(|next| small(next, t.muted)));
        let lines_height: f32 = lines.iter().map(|galley| galley.size().y).sum();
        let held_height = if row.held.is_some() { theme::ROW } else { 0.0 };
        let height =
            (what.size().y + lines_height + held_height + 2.0 * theme::ROW_GAP).max(theme::ROW);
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
            top + what.size().y / 2.0,
        );
        self.mark(ui, first);
        let x = rect.left() + left;
        let mut at = top + what.size().y;
        ui.painter().galley(Pos2::new(x, top), what, t.text);
        for (n, line) in lines.into_iter().enumerate() {
            let next = at + line.size().y;
            let colour = if n == 0 {
                row.tone.tone().colour(t)
            } else {
                t.muted
            };
            ui.painter().galley(Pos2::new(x, at), line, colour);
            at = next;
        }
        let mut painted = Painted {
            response,
            card: None,
            copy: None,
            ask: None,
            reorder: None,
        };
        self.held(
            ui,
            Rect::from_min_size(Pos2::new(x, at), Vec2::new(room, held_height)),
            &mut painted,
        );
        let strip = Rect::from_min_size(
            Pos2::new(rect.right() - theme::PAD - presses, top),
            Vec2::new(presses, theme::ROW),
        );
        self.presses(ui, strip, &mut painted);
        let places = Rect::from_min_size(
            Pos2::new(rect.right() - theme::PAD - moves, top),
            Vec2::new(moves, theme::ROW),
        );
        self.places(ui, places, &mut painted);
        if opens {
            painted.response = painted.response.on_hover_cursor(CursorIcon::PointingHand);
        }
        painted
    }

    /// The mark, centred on `at`: the place as a number, a spinner in blue, or two bars in amber.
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

    /// Copy as prompt and Open in my session, in a line of their own under the words.
    fn held(&self, ui: &mut Ui, strip: Rect, painted: &mut Painted) {
        let Some(held) = &self.row.held else { return };
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(strip)
                .layout(Layout::left_to_right(Align::Center))
                .id_salt(("queue-held", &self.row.key)),
        );
        child.spacing_mut().item_spacing.x = theme::WIDE_GAP;
        match held.links(&mut child) {
            Some(HeldGo::Copy(prompt)) => painted.copy = Some(prompt),
            Some(HeldGo::Mine(key)) => painted.card = Some(CardAction::HeldMine { key }),
            None => {}
        }
    }

    /// Move up and Move down at the right of the first line of a PR that waits: each greyed at its end of the queue. A press is
    /// your own order as the move leaves it, which `prw` worked out.
    fn places(&self, ui: &mut Ui, strip: Rect, painted: &mut Painted) {
        let Some(moves) = &self.row.moves else { return };
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(strip)
                .layout(Layout::left_to_right(Align::Center))
                .id_salt(("queue-moves", &self.row.key)),
        );
        child.spacing_mut().item_spacing.x = theme::NO_GAP;
        for (icon, name, way) in [
            (Icon::ArrowUp, "Move up", &moves.up),
            (Icon::ArrowDown, "Move down", &moves.down),
        ] {
            let pressed = child
                .add_enabled_ui(way.is_some(), |ui| {
                    widgets::icon_button_tip(ui, icon, name, name, false).clicked()
                })
                .inner;
            if let (true, Some(reorder)) = (pressed, way) {
                painted.reorder = Some(reorder.clone());
            }
        }
    }

    /// The presses at the right of the first line: Pause or Resume, then Stop, which asks first.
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
        };
        painted.card = Running::press_line(&mut child, &on, &row.presses, &mut painted.ask);
    }
}

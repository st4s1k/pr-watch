// One PR of someone else in the PR reviews pane, painted by hand as a My PRs row is: a first line with the mark of whose
// move it is, the title and the checks mark; under it, muted, the repo, the PR's number as a link, who wrote it, how long
// it has waited and the state's words in the colour of its tone. The words are cut with "…" at the row's right edge and
// show whole on hover. A row whose card can open has a caret before its mark, and a click on the row opens the card under it.
// The Quiet row of a PR held by hand has Back to Your turn, a blue word at the right of its first line, a press of its own.
use crate::reviews::{CardPress, Checks, ReviewRow};
use crate::rowactions::RowAction;
use eframe::egui::{
    self, Align, Color32, FontId, Galley, Layout, Pos2, Rect, Response, Role, Sense, Stroke,
    TextWrapMode, Ui, UiBuilder, Vec2, WidgetInfo,
};
use prw_ui::icons::Icon;
use prw_ui::theme;
use prw_ui::{controls, widgets};
use std::sync::Arc;

/// How many lines a row has.
const LINES: usize = 2;

/// What painting a row gave.
pub struct Painted {
    /// The row's click: a click on its link or on Back to Your turn is none.
    pub response: Response,
    /// Back to Your turn was pressed.
    pub back: bool,
    /// The row's Stages chip was pressed.
    pub stages: bool,
}

/// A row, with `now` to say how long it has waited.
pub struct ReviewRowView<'a> {
    pub row: &'a ReviewRow,
    pub now: i64,
    /// The caret before the mark while the card can open: `Some(open)`. None for a row with no card to open, or whose card
    /// always shows.
    pub caret: Option<bool>,
    /// A card stands under the row, so the row draws no line at its foot: the card does.
    pub joined: bool,
}

impl ReviewRowView<'_> {
    /// How far the row's words start from its left edge: after the mark, and after the caret when it has one. A card under
    /// the row starts its words there too.
    pub fn text_left(caret: bool) -> f32 {
        let lead = if caret { theme::CARET } else { theme::NO_GAP };
        theme::PAD + lead + theme::CARET + theme::SMALL_GAP
    }

    /// Paints the row across the free width: its response (a click on a row that has a caret opens its card) and whether Back
    /// to Your turn was pressed.
    pub fn show(&self, ui: &mut Ui) -> Painted {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let high = theme::ROW * LINES as f32;
        let sense = match self.caret {
            Some(_) => Sense::click(),
            None => Sense::hover(),
        };
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), high), sense);
        response.widget_info(|| match self.caret {
            Some(open) => WidgetInfo::selected(Role::Button, true, open, row.label()),
            None => WidgetInfo::labeled(Role::Label, true, row.label()),
        });
        if response.hovered() {
            ui.painter().rect_filled(rect, 0.0, t.hover);
        }
        if !self.joined {
            ui.painter().hline(
                rect.x_range(),
                rect.bottom(),
                Stroke::new(theme::KIT_STROKE, t.hair),
            );
        }
        let first = rect.top() + theme::ROW / 2.0;
        let second = first + theme::ROW;
        let mut mark_at = rect.left() + theme::PAD + theme::CARET / 2.0;
        if let Some(open) = self.caret {
            widgets::caret(ui, Pos2::new(mark_at, first), open);
            mark_at += theme::CARET;
        }
        widgets::mark(ui, Pos2::new(mark_at, first), row.mark.mark());
        let left = rect.left() + Self::text_left(self.caret.is_some());
        let right = rect.right() - theme::PAD;
        let (stages, back, title_right) = self.tools(ui, left, right, first);
        self.title(ui, left, title_right, first);
        let cut = self.details(ui, left, right, second);
        let response = if cut {
            response.on_hover_text(format!("{}\n{}", row.tip(), row.words))
        } else {
            response.on_hover_text(row.tip())
        };
        Painted {
            response,
            back,
            stages,
        }
    }

    /// Stages and, on a Quiet row, Back to Your turn at the right of the first line, in a child of its own so a press on them is
    /// no click on the row: whether each was pressed, and how far the title may reach.
    fn tools(&self, ui: &mut Ui, left: f32, right: f32, cy: f32) -> (bool, bool, f32) {
        let half = theme::ROW / 2.0;
        let strip = Rect::from_min_max(Pos2::new(left, cy - half), Pos2::new(right, cy + half));
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(strip)
                .layout(Layout::right_to_left(Align::Center))
                .id_salt(("review-tools", &self.row.key)),
        );
        child.spacing_mut().item_spacing.x = theme::WIDE_GAP;
        let stages = RowAction::chip(&mut child, "Stages")
            .on_hover_text("The states this PR went through and is in")
            .clicked();
        let back = self
            .row
            .back
            .as_ref()
            .is_some_and(|CardPress { words, tip, .. }| {
                widgets::link(&mut child, words, false)
                    .on_hover_text(tip)
                    .clicked()
            });
        (stages, back, child.min_rect().left() - theme::WIDE_GAP)
    }

    /// The title, then the checks mark, cut before `right`.
    fn title(&self, ui: &mut Ui, left: f32, right: f32, cy: f32) {
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let mark = match row.checks {
            Checks::Green => Some((Icon::Check, t.green)),
            Checks::Red => Some((Icon::Cross, t.red)),
            Checks::None => None,
        };
        let taken = mark.map_or(0.0, |_| theme::ICON + theme::SMALL_GAP);
        let galley = widgets::truncated(
            ui,
            &row.title,
            theme::semibold(theme::BODY),
            t.text,
            right - left - taken,
        );
        let width = galley.size().x;
        ui.painter()
            .galley(Pos2::new(left, cy - galley.size().y / 2.0), galley, t.text);
        if let Some((icon, colour)) = mark {
            let at = Pos2::new(left + width + theme::SMALL_GAP + theme::ICON / 2.0, cy);
            icon.paint(
                ui,
                Rect::from_center_size(at, Vec2::splat(theme::ICON)),
                colour,
            );
        }
    }

    /// The muted line: "api · #212 ↗ · by Lena Kim · 1 h · Lena asked for a look". True when the state's words were cut.
    fn details(&self, ui: &mut Ui, left: f32, right: f32, cy: f32) -> bool {
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let mut line = Line::of(ui, left, cy);
        line.put(&row.repo, theme::regular(theme::BODY), t.muted);
        line.dot();
        line.link(format!("#{} ↗", row.number), &row.url, &row.key);
        if let Some(by) = row.by() {
            line.dot();
            let tip = (!row.author.is_empty()).then_some(row.author.as_str());
            line.hover(
                format!("by {by}"),
                theme::regular(theme::BODY),
                t.muted,
                tip,
            );
        }
        if let Some(age) = row.age(self.now) {
            line.dot();
            let colour = if row.old { t.amber } else { t.muted };
            line.put(age, theme::regular(theme::BODY), colour);
        }
        if row.words.is_empty() {
            return false;
        }
        line.dot();
        let colour = row.words_tone().colour(t);
        line.fit(&row.words, theme::semibold(theme::BODY), colour, right)
    }
}

/// A line of words laid left to right from `x` at height `cy`, each piece after the one before.
struct Line<'a> {
    ui: &'a mut Ui,
    x: f32,
    cy: f32,
    dot: Arc<Galley>,
}

impl<'a> Line<'a> {
    fn of(ui: &'a mut Ui, x: f32, cy: f32) -> Self {
        let faint = theme::tokens(ui.ctx()).faint;
        let dot =
            ui.painter()
                .layout_no_wrap(" · ".to_string(), theme::regular(theme::BODY), faint);
        Line { ui, x, cy, dot }
    }

    /// One piece in `colour`, as it is.
    fn put(&mut self, words: impl Into<String>, font: FontId, colour: Color32) {
        let galley = self.ui.painter().layout_no_wrap(words.into(), font, colour);
        self.set(galley, colour);
    }

    fn dot(&mut self) {
        let faint = theme::tokens(self.ui.ctx()).faint;
        self.set(Arc::clone(&self.dot), faint);
    }

    fn set(&mut self, galley: Arc<Galley>, colour: Color32) {
        let at = Pos2::new(self.x, self.cy - galley.size().y / 2.0);
        self.x += galley.size().x;
        self.ui.painter().galley(at, galley, colour);
    }

    /// A piece with a hover text of its own (the author's login), when there is one.
    fn hover(
        &mut self,
        words: impl Into<String>,
        font: FontId,
        colour: Color32,
        tip: Option<&str>,
    ) {
        let from = self.x;
        self.put(words, font, colour);
        if let Some(tip) = tip {
            let size = Vec2::new(self.x - from, theme::ROW);
            let rect = Rect::from_min_size(Pos2::new(from, self.cy - size.y / 2.0), size);
            // its own id: the next widget of this Ui must not get the same one
            let id = self.ui.next_auto_id();
            self.ui.skip_ahead_auto_ids(1);
            self.ui
                .interact(rect, id, Sense::hover())
                .on_hover_text(tip);
        }
    }

    /// A link that opens `url`, a child of its own so a click on it is no click on the row.
    fn link(&mut self, words: String, url: &str, key: &str) {
        let t = theme::tokens(self.ui.ctx());
        let galley = self
            .ui
            .painter()
            .layout_no_wrap(words, theme::regular(theme::BODY), t.blue);
        let size = galley.size();
        let at = Rect::from_min_size(Pos2::new(self.x, self.cy - size.y / 2.0), size);
        self.x += size.x;
        let mut child = self
            .ui
            .new_child(UiBuilder::new().max_rect(at).id_salt(("review-link", key)));
        child.style_mut().wrap_mode = Some(TextWrapMode::Extend);
        if url.is_empty() {
            child.label(egui::RichText::new(galley.text()).color(t.blue));
        } else {
            controls::web_link(&mut child, galley.text(), url);
        }
    }

    /// The last piece, cut with "…" before `right`. True when it was cut.
    fn fit(&mut self, words: &str, font: FontId, colour: Color32, right: f32) -> bool {
        let room = (right - self.x).max(0.0);
        let galley = widgets::truncated(self.ui, words, font, colour, room);
        let cut = galley.elided;
        let at = Pos2::new(self.x, self.cy - galley.size().y / 2.0);
        self.ui.painter().galley(at, galley, colour);
        cut
    }
}

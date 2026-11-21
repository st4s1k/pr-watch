// Shared helpers for striped egui_extras tables: column header strip, inset frame, builder defaults, hovered row
// memory, and full-row tints and left bars that span the half-gap between cells.
use crate::theme::{self, CONTROL_HIGH};
use egui::{self, Align, Color32, Context, Id, Layout, Rect, Sense, Ui};
use egui_extras::TableBuilder;

/// Shared helpers for striped tables
pub struct TableParts;

impl TableParts {
    /// A table's column names: as high as a cell's text with a line of air, dim, over a hairline
    pub const HEAD_HIGH: f32 = 20.0;
    /// A table row is as high as a control, so a row's button fills it and its words sit in the middle
    pub const ROW_HIGH: f32 = CONTROL_HIGH;
    /// A row with a line under its title: two lines of text and a point of air
    pub const TWO_HIGH: f32 = 34.0;

    /// A table's inset: the half-gap a striped row and the column names' strip run past the cells, so they end where
    /// the section's words end instead of past them
    pub fn inset<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(3, 0))
            .show(ui, add)
            .inner
    }

    /// A column name's cell: the names' row has a fill of its own and a hairline under it, each cell painting wider by
    /// half the gap to its neighbours so the parts meet in one strip
    pub fn head_cell(ui: &Ui) {
        let t = theme::tokens(ui.ctx());
        let r = ui.max_rect();
        let half = ui.spacing().item_spacing.x / 2.0;
        let strip = r.expand2(egui::vec2(half, 0.0));
        // a cell's clip is its own rect, which would cut the half-gap it paints into its neighbour's
        let mut p = ui.painter().clone();
        p.set_clip_rect(ui.clip_rect().expand2(egui::vec2(half, 1.0)));
        p.rect_filled(strip, 0.0, t.head);
        p.hline(
            strip.x_range(),
            strip.bottom() - 0.5,
            egui::Stroke::new(1.0, t.hair),
        );
    }

    /// A striped, click-sensitive `TableBuilder` with the shared defaults
    pub fn builder<'a>(ui: &'a mut Ui, key: &str) -> TableBuilder<'a> {
        TableBuilder::new(ui)
            .id_salt(key)
            .vscroll(false)
            .striped(true)
            .cell_layout(Layout::left_to_right(Align::Center))
            .sense(Sense::click())
    }

    fn hovered_id(key: &str) -> Id {
        Id::unique(("board-window-hovered", key))
    }

    /// The row of the table `key` the pointer is on (its place on the page), as the last frame found it
    pub fn hovered_row(ctx: &Context, key: &str) -> Option<usize> {
        ctx.data(|d| d.get_temp::<usize>(Self::hovered_id(key)))
    }

    /// Records the hovered row of the table `key` for the next frame
    pub fn set_hovered_row(ctx: &Context, key: &str, row: Option<usize>) {
        ctx.data_mut(|d| match row {
            Some(i) => {
                d.insert_temp(Self::hovered_id(key), i);
            }
            None => {
                d.remove::<usize>(Self::hovered_id(key));
            }
        });
    }

    /// Paints a row tint over this cell and the half-gap to its neighbours, returning the painted strip
    pub fn row_tint(ui: &Ui, colour: Color32) -> Rect {
        let half = egui::vec2(ui.spacing().item_spacing.x / 2.0, 0.0);
        let mut p = ui.painter().clone();
        p.set_clip_rect(ui.clip_rect().expand2(half));
        let strip = ui.max_rect().expand2(half);
        p.rect_filled(strip, 0.0, colour);
        strip
    }

    /// Paints a 2 pt left accent bar on the first cell of a row, returning the cell's full strip
    pub fn row_bar(ui: &Ui, colour: Color32) -> Rect {
        let half = egui::vec2(ui.spacing().item_spacing.x / 2.0, 0.0);
        let mut p = ui.painter().clone();
        p.set_clip_rect(ui.clip_rect().expand2(half));
        let strip = ui.max_rect().expand2(half);
        p.rect_filled(
            Rect::from_min_size(strip.min, egui::vec2(2.0, strip.height())),
            0.0,
            colour,
        );
        strip
    }
}

use crate::theme::{self, CONTROL_HIGH};
use egui::{self, Align, Color32, Context, Id, Layout, Rect, Sense, Ui};
use egui_extras::{Size, Strip, StripBuilder, TableBuilder};

pub struct TableParts;

impl TableParts {
    pub const HEAD_HIGH: f32 = 20.0;
    pub const ROW_HIGH: f32 = CONTROL_HIGH;
    pub const TWO_HIGH: f32 = 34.0;

    pub fn row_strip(
        ui: &mut Ui,
        key: impl egui::AsIdSalt,
        high: f32,
        cols: &[Size],
        tint: Option<Color32>,
        add: impl FnOnce(&mut Strip<'_, '_>),
    ) {
        ui.push_id(key, |ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), high),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_height(high);
                    ui.set_max_height(high);
                    if let Some(colour) = tint {
                        ui.painter().rect_filled(ui.max_rect(), 0.0, colour);
                    }
                    let mut builder = StripBuilder::new(ui)
                        .clip(true)
                        .cell_layout(Layout::left_to_right(Align::Center));
                    for &col in cols {
                        builder = builder.size(col);
                    }
                    builder.horizontal(|mut strip| add(&mut strip));
                },
            );
        });
    }

    pub fn inset<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        egui::Frame::new()
            .inner_margin(theme::TABLE_INSET)
            .show(ui, add)
            .inner
    }

    pub fn bar_gap(ui: &Ui) -> f32 {
        (theme::TABLE_ROW_BAR + theme::TABLE_ROW_BAR_GAP - ui.spacing().item_spacing.x / 2.0)
            .max(theme::NO_GAP)
    }

    pub fn head_cell(ui: &Ui) {
        let t = theme::tokens(ui.ctx());
        let r = ui.max_rect();
        let half = ui.spacing().item_spacing.x / 2.0;
        let strip = r.expand2(egui::vec2(half, 0.0));
        let mut p = ui.painter().clone();
        p.set_clip_rect(ui.clip_rect().expand2(egui::vec2(half, 1.0)));
        p.rect_filled(strip, 0.0, t.head);
        p.hline(
            strip.x_range(),
            strip.bottom() - 0.5,
            egui::Stroke::new(1.0, t.hair),
        );
    }

    pub fn builder<'a>(ui: &'a mut Ui, key: &str) -> TableBuilder<'a> {
        ui.spacing_mut().item_spacing.y = theme::NO_GAP;
        TableBuilder::new(ui)
            .id_salt(key)
            .vscroll(false)
            .striped(true)
            .cell_layout(Layout::left_to_right(Align::Center))
            .sense(Sense::click())
    }

    pub fn striped(ui: &mut Ui, key: impl egui::AsIdSalt) -> TableBuilder<'_> {
        ui.spacing_mut().item_spacing.y = theme::NO_GAP;
        TableBuilder::new(ui)
            .id_salt(key)
            .vscroll(false)
            .striped(true)
            .cell_layout(Layout::left_to_right(Align::Center))
    }

    fn hovered_id(key: &str) -> Id {
        Id::unique(("board-window-hovered", key))
    }

    pub fn hovered_row(ctx: &Context, key: &str) -> Option<usize> {
        ctx.data(|d| d.get_temp::<usize>(Self::hovered_id(key)))
    }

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

    pub fn row_tint(ui: &Ui, colour: Color32) -> Rect {
        let half = egui::vec2(ui.spacing().item_spacing.x / 2.0, 0.0);
        let mut p = ui.painter().clone();
        p.set_clip_rect(ui.clip_rect().expand2(half));
        let strip = ui.max_rect().expand2(half);
        p.rect_filled(strip, 0.0, colour);
        strip
    }

    pub fn row_bar(ui: &Ui, colour: Color32) -> Rect {
        let half = egui::vec2(ui.spacing().item_spacing.x / 2.0, 0.0);
        let mut p = ui.painter().clone();
        p.set_clip_rect(ui.clip_rect().expand2(half));
        let strip = ui.max_rect().expand2(half);
        p.rect_filled(
            Rect::from_min_size(strip.min, egui::vec2(theme::TABLE_ROW_BAR, strip.height())),
            0.0,
            colour,
        );
        strip
    }
}

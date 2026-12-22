use crate::controls::Controls;
use crate::discuss::Discuss;
use crate::rowmenu::RowMenu;
use crate::tables::{Row, Table};
use eframe::egui::Ui;
use prw_ui::splitrow::SplitRow;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faces {
    Worded,
    Icons,
}

impl Faces {
    pub fn button_w(self, ui: &Ui, words: &str) -> f32 {
        match self {
            Faces::Worded => Controls::row_button_w(ui, words),
            Faces::Icons => Controls::quiet_w(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowSlot {
    pub faces: Faces,
    pub width: f32,
}

impl RowSlot {
    pub fn of(ui: &Ui, t: &Table, rows: &[Row], faces: Faces) -> Self {
        let width = rows
            .iter()
            .map(|r| Self::row_w(ui, t, r, faces))
            .fold(0.0, f32::max);
        Self { faces, width }
    }

    pub fn row_w(ui: &Ui, t: &Table, r: &Row, faces: Faces) -> f32 {
        let discuss = r.discuss.as_ref().map_or(0.0, |_| {
            Discuss::buttons_w(ui, r.picture_url.is_some(), faces)
        });
        if r.cut.is_some() {
            return RowMenu::cut_w(ui, discuss);
        }
        SplitRow::sum_w(ui, &[discuss, RowMenu::actions_w(ui, t, r, faces)])
    }
}

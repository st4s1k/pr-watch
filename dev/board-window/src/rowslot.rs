use crate::controls::Controls;
use crate::discuss::Discuss;
use crate::rowmenu::RowMenu;
use crate::run::Cmd;
use crate::tables::{Row, Table};
use crate::Board;
use eframe::egui::Ui;
use prw_ui::icons::Icon;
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

struct Offer<'a> {
    icon: Icon,
    words: &'a str,
    cmd: Cmd,
}

pub struct RowOffers<'a>(Vec<Offer<'a>>);

impl<'a> RowOffers<'a> {
    pub fn of_all(t: &Table<'a>, rows: &[Row]) -> Vec<Self> {
        rows.iter().map(|r| Self::of(t, r)).collect()
    }

    fn of(t: &Table<'a>, r: &Row) -> Self {
        if !r.takes_actions() {
            return Self(vec![]);
        }
        let offers = t.actions.iter().map(|&(icon, words)| Offer {
            icon,
            words,
            cmd: (t.act)(words, r),
        });
        Self(offers.filter(|o| !o.cmd.is_empty()).collect())
    }

    pub fn width(&self, ui: &Ui, r: &Row, faces: Faces) -> f32 {
        let discuss = r.discuss.as_ref().map_or(0.0, |_| {
            Discuss::buttons_w(ui, r.picture_url.is_some(), faces)
        });
        if r.cut.is_some() {
            return RowMenu::cut_w(ui, discuss);
        }
        let own = self.0.iter().map(|o| faces.button_w(ui, o.words));
        let widths: Vec<f32> = std::iter::once(discuss).chain(own).collect();
        SplitRow::sum_w(ui, &widths)
    }

    pub fn show(&self, ui: &mut Ui, b: &mut Board, r: &Row, faces: Faces) {
        for o in &self.0 {
            Controls::slot_action(ui, b, faces, o.icon, o.words, &r.title, o.cmd.clone());
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowSlot {
    pub faces: Faces,
    pub width: f32,
}

impl RowSlot {
    pub fn of(ui: &Ui, rows: &[Row], offers: &[RowOffers<'_>], faces: Faces) -> Self {
        let width = rows
            .iter()
            .zip(offers)
            .map(|(r, own)| own.width(ui, r, faces))
            .fold(0.0, f32::max);
        Self { faces, width }
    }
}

#[cfg(test)]
#[path = "tests/rowslot.rs"]
mod tests;

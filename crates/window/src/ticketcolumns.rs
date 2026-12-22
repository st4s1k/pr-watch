use crate::tickets::{TicketGroup, TicketRow};
use eframe::egui::Ui;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme;
use prw_ui::widgets;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Columns {
    pub priority: f32,
    pub points: f32,
    pub status: f32,
}

impl Columns {
    pub fn wide(&self) -> f32 {
        [self.priority, self.points, self.status]
            .into_iter()
            .filter(|wide| *wide > 0.0)
            .map(|wide| wide + theme::WIDE_GAP)
            .sum()
    }

    pub fn of(ui: &Ui, groups: &[TicketGroup]) -> Columns {
        let rows = || {
            groups
                .iter()
                .flat_map(TicketGroup::all_rows)
                .flat_map(|row| std::iter::once(row).chain(&row.subtasks))
        };
        let widest = |words: BTreeSet<&str>, width: fn(&Ui, &str) -> f32| {
            words
                .into_iter()
                .map(|word| width(ui, word))
                .fold(0.0, f32::max)
        };
        Columns {
            priority: widest(
                rows()
                    .filter(|row| !row.quiet.priority)
                    .map(TicketRow::priority_mark)
                    .collect(),
                SplitRow::label_w,
            ),
            points: widest(
                rows().map(TicketRow::points_number).collect(),
                SplitRow::label_w,
            ),
            status: widest(
                rows()
                    .filter(|row| !row.quiet.status)
                    .map(|row| row.status.as_str())
                    .collect(),
                widgets::status_width,
            ),
        }
    }
}

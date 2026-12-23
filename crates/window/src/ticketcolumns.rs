use crate::folds::Folds;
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

    pub fn of(ui: &Ui, groups: &[TicketGroup], folds: &Folds) -> Columns {
        let mut shown = Vec::new();
        for group in groups {
            if group.fold && !folds.open(&Folds::status(&group.id), group.open) {
                continue;
            }
            Self::push_rows(&group.rows, folds, &mut shown);
            for inner in &group.sprints {
                if folds.open(&Folds::status(&inner.id), inner.open) {
                    Self::push_rows(&inner.rows, folds, &mut shown);
                }
            }
        }
        let widest = |words: BTreeSet<&str>, width: fn(&Ui, &str) -> f32| {
            words
                .into_iter()
                .map(|word| width(ui, word))
                .fold(0.0, f32::max)
        };
        Columns {
            priority: widest(
                shown
                    .iter()
                    .copied()
                    .filter(|row| !row.quiet.priority)
                    .map(TicketRow::priority_mark)
                    .collect(),
                |ui, word| SplitRow::label_w(ui, word),
            ),
            points: widest(
                shown
                    .iter()
                    .copied()
                    .map(TicketRow::points_number)
                    .collect(),
                |ui, word| SplitRow::label_w(ui, word),
            ),
            status: widest(
                shown
                    .iter()
                    .copied()
                    .filter(|row| !row.quiet.status)
                    .map(|row| row.status.as_str())
                    .collect(),
                widgets::status_width,
            ),
        }
    }

    fn push_rows<'a>(rows: &'a [TicketRow], folds: &Folds, out: &mut Vec<&'a TicketRow>) {
        for row in rows {
            out.push(row);
            if row.opens() && folds.open(&Folds::ticket(&row.key), false) {
                Self::push_rows(&row.subtasks, folds, out);
            }
        }
    }
}

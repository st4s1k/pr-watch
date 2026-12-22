use crate::tickets::{TicketGroup, TicketRow};
use eframe::egui::{Color32, Ui};
use prw_ui::theme;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Columns {
    pub priority: f32,
    pub points: f32,
    pub status: f32,
}

impl Columns {
    pub fn of(ui: &Ui, groups: &[TicketGroup]) -> Columns {
        let width = |words: &str| {
            if words.is_empty() {
                return 0.0;
            }
            ui.painter()
                .layout_no_wrap(
                    words.to_owned(),
                    theme::regular(theme::BODY),
                    Color32::TRANSPARENT,
                )
                .size()
                .x
        };
        let rows = groups
            .iter()
            .flat_map(TicketGroup::all_rows)
            .flat_map(|row| std::iter::once(row).chain(&row.subtasks));
        rows.fold(Columns::default(), |columns, row: &TicketRow| Columns {
            priority: if row.quiet.priority {
                columns.priority
            } else {
                columns.priority.max(width(row.priority_mark()))
            },
            points: if row.points.is_empty() {
                columns.points
            } else {
                columns.points.max(width(row.points_number()))
            },
            status: if row.quiet.status {
                columns.status
            } else {
                columns
                    .status
                    .max(prw_ui::widgets::status_width(ui, &row.status))
            },
        })
    }
}

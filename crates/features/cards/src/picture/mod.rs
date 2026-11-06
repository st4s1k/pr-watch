//! The Stages pictures: a PR's and a ticket's step drawn from their tables at hand-placed places (`pr_layout`,
//! `step_layout`); the review pass's four boxes in a grid (`grid`). The page lights them (ui/statemap/maplit.js).
mod arrows;
#[cfg(test)]
mod check;
mod draw;
mod geometry;
pub mod grid;
mod layout;
#[cfg(test)]
mod looks;
mod pr_layout;
mod pr_routes;
mod step_layout;

pub use draw::rules;
pub use layout::Layout;
pub use pr_layout::PR;
pub use step_layout::STEP;

use prw_core::table::TableDef;

/// The picture of `table` at `layout`'s places, without a style of its own.
pub fn draw(part: &str, title: &str, table: &TableDef, layout: &Layout) -> String {
    draw::svg(part, title, table, layout)
}

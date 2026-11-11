//! The Stages pictures: a PR's and a ticket's step drawn from their tables at hand-placed places (`pr_layout`,
//! `step_layout`, `review_layout`), each a `Map`. The page lights them (ui/statemap/maplit.js).
mod arrows;
#[cfg(test)]
mod check;
mod draw;
mod geometry;
mod layout;
#[cfg(test)]
mod looks;
mod map;
mod pr_layout;
mod pr_routes;
mod review_layout;
mod step_layout;

pub use draw::rules;
pub use map::Map;
pub use pr_layout::PR;
pub use review_layout::REVIEW;
pub use step_layout::STEP;

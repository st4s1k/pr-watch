//! The Stages pictures: a PR's and a ticket's step drawn from their tables at hand-placed places (`pr_layout`,
//! `step_layout`, `pass_layout`), each a `Map`. The page lights them (ui/statemap/maplit.js).
mod arrows;
#[cfg(test)]
mod check;
mod draw;
mod geometry;
mod layout;
#[cfg(test)]
mod looks;
mod map;
mod pass_layout;
mod pr_layout;
mod pr_routes;
mod step_layout;

pub use draw::rules;
pub use map::Map;
pub use pass_layout::PASS;
pub use pr_layout::PR;
pub use step_layout::STEP;

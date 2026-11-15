//! The Stages pictures: a PR's and a ticket's step drawn from their tables at hand-placed places (`Part`), each a
//! `Map`. The page lights them (ui/statemap/maplit.js).
mod arrows;
#[cfg(test)]
mod check;
mod geometry;
mod layout;
mod map;
mod part;

pub use map::Map;
pub use part::Part;

//! The page's cards from the kept states and pictures: a PR's state, owner and facts are read, never worked out again.
//! `status` is /api/status, `summary` is /api/summary, `map` and `diagram` are the Stages map, `public` is
//! `prw cards --json`. `minestate` is a My PRs card's state, `minesteps` its steps and `minefold` its Not ready fold
//! (with `mineitems` and `mineowners` under it), which the page only reads; `mineopens` is what a finding and a
//! comment row open to (with `minereplies` and `mineownerline`); `mineband` is the My PRs band with each card's row,
//! which the htmx page writes out.
mod card;
mod diagram;
mod github;
mod items;
mod map;
mod merge_notes;
mod merged;
mod mergeline;
pub mod mineband;
mod mineentry;
pub mod minefold;
mod mineitems;
pub mod mineopens;
mod mineownerline;
mod mineowners;
mod minequeue;
mod minereplies;
mod minerow;
pub mod minestate;
pub mod minesteps;
mod picture;
mod push_notes;
mod ready;
mod review_map;
mod review_notes;
mod reviewed;
mod rounds;
mod said;
mod status;
mod steps;
mod team;
mod turn;

pub use card::Card;
pub use diagram::{diagram, Part};
pub use map::{map, Which};
pub use review_map::ReviewMap;
pub use status::{public, status, summary};

//! The page's cards from the kept states and pictures: a PR's state, owner and facts are read, never worked out again.
//! `status` is /api/status, `summary` is /api/summary, `map` and `diagram` are the Stages map, `public` is
//! `prw cards --json`. `minestate` is a My PRs card's state, which the page only reads; `mineband` is the My PRs band
//! with each card's row, which the htmx page writes out.
mod calls;
mod diagram;
mod github;
mod map;
mod merged;
mod mergeline;
pub mod mineband;
mod mineentry;
mod minelayers;
mod minequeue;
mod minerow;
pub mod minestate;
mod picture;
mod read;
mod ready;
mod review_map;
mod reviewed;
mod rounds;
mod said;
mod status;
mod steps;
mod team;
mod turn;

pub use diagram::{diagram, Part};
pub use map::{map, Which};
pub use read::{all, all_in, Card};
pub use status::{public, status, summary};

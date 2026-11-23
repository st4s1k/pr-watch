//! The page's cards from the kept states and pictures: a PR's state, owner and facts are read, never worked out again.
//! `status` is /api/status, `summary` is /api/summary, `map` is the Stages map and `Part` draws its pictures, `public` is
//! `prw cards --json`. `minestate` is a My PRs card's state, `minesteps` its steps and `minefold` its Not ready fold
//! (with `mineitems` and `mineowners` under it), which the page only reads; `mineopens` is what a finding and a
//! comment row open to (with `minereplies` and `mineownerline`), and so does every other row (`minecheck`, `minehanded`,
//! `minebehind` and `minewait`); `minereview` is the Review row (with `minecriteria`, `minefacts` and `minesettled`);
//! `MineBand` is the My PRs band with each card's row,
//! which the htmx page writes out, `minegroups` is the band's cards grouped by ticket for the native window, and
//! `reviewband` is the PR reviews bands (`reviewrow` each PR's row, `queueorder` the order PRs wait in) for it, and
//! `reviewqueue` the Review queue's two queues.
mod card;
pub mod cover;
mod did;
mod filenames;
mod github;
mod items;
mod map;
mod merge_notes;
mod merged;
pub mod mergedlists;
mod mergedrow;
mod mergeline;
pub mod mineband;
mod minebehind;
mod minecheck;
mod minecriteria;
mod mineentry;
mod minefacts;
pub mod minefold;
mod minego;
pub mod minegroups;
mod minehanded;
mod mineitems;
pub mod mineopens;
mod mineownerline;
mod mineowners;
mod minequeue;
mod minereplies;
pub mod minereview;
mod minerow;
mod minesettled;
pub mod minestate;
pub mod minesteps;
mod minetell;
mod minewait;
pub mod panel;
mod panelbar;
mod picture;
mod push_notes;
mod queueorder;
mod ready;
pub mod recent;
mod review_map;
mod review_notes;
pub mod reviewband;
mod reviewcard;
mod reviewed;
mod reviewgo;
pub mod reviewqueue;
mod reviewrow;
mod reviewrun;
mod stagelit;
mod stages;
mod status;
mod team;
mod turn;
pub mod watched;

pub use card::Card;
pub use did::Did;
pub use map::{map, Which};
pub use picture::Part;
pub use review_map::ReviewMap;
pub use stages::Stages;
pub use status::{public, status, summary};

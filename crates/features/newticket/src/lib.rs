pub mod api;
pub mod bodydiff;
pub mod card;
mod create;
mod draft;
mod error;
mod made;
pub use error::Error;
mod plan;
mod update;
pub mod words;

#[cfg(test)]
#[path = "tests/world.rs"]
mod world;

#[cfg(test)]
#[path = "tests/duringpress.rs"]
mod duringpress;

#[cfg(test)]
#[path = "tests/lostpress.rs"]
mod lostpress;

#[cfg(test)]
#[path = "tests/random_texts.rs"]
mod random_texts;

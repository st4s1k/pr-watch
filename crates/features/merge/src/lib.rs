mod act;
mod ask;
pub mod branch;
pub mod checks;
mod error;
pub mod merge;
pub mod waits;

pub use act::register;
pub use error::Error;

#[cfg(test)]
#[path = "tests/world.rs"]
mod world;

mod bash;
mod builds;
mod error;
mod ghcall;
mod gitcall;
mod keptoff;
mod kinds;
mod limits;
mod pass;
mod prwcall;
mod reads;
mod refused;
mod scripts;
mod search;
mod shell;
mod tools;
mod words;

pub use builds::starts_build;
pub use error::Error;
pub use kinds::{has_word, parse as parse_kind, says, spec, Spec};
pub use limits::{CacheUsage, Locate, Place, Tracked};
pub use pass::{hook, hook_for, mac_waits};
pub use words::KindWords;

#[cfg(test)]
#[path = "tests/world.rs"]
mod world;

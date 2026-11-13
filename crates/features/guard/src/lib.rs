//! The guard: the line between PR Watch's sessions and your computer. `prw guard <limits>` is the PreToolUse hook of a
//! session (the tool call's JSON on stdin); a refusal is exit 2 and one line saying what to do instead. Each kind of
//! session has one word table (`kinds`); the permission rules and the first prompt's block come from it (`words`).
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
mod shell;
mod tools;
mod words;

pub use builds::starts_build;
pub use error::Error;
pub use kinds::{has_word, names as kind_names, parse as parse_kind, says, spec, Spec};
pub use pass::{hook, mac_waits};
pub use words::{block, kind_words, permissions, skill_name};

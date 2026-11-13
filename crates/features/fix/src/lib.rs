//! Fixing, owned by the fix session (kind fix, pr-fix): started for a PR's open findings and teammates' comments when
//! Auto-fix is on, after its owner before it had 10 minutes. Here are its words (`prw settled`, `prw your-call` ...), the
//! card's presses (Send, the Auto-fix switch, Tell, a comment's Mark and Post) and what the app does after each check.
mod act;
pub mod autofix;
pub mod claim;
pub mod comments;
mod error;
mod finding;
pub mod hand;
pub mod holder;
pub mod items;
mod message;
mod nudge;
pub mod press;
pub mod report;
pub mod settled;
pub use prw_sessions::tell;
pub mod taken;
pub mod thread;
mod unblocked;

pub use act::register;
pub use error::Error;

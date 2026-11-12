//! Chats: one chat part that any use drives by a spec in code. It gives each use its thread, a session of its own, the
//! words that session says (`prw chat`), its talk with the sessions of its card (`prw sessions <chat> ...`), the files
//! and texts sent with a message (`attach`) and the idle end. The uses are the New ticket chat and the Ticket chat; the
//! New ticket chat's draft is prw-newticket's. A chat's record and thread are `prw_core::chat`'s.
pub mod api;
pub mod ask;
pub mod attach;
pub mod card;
pub mod card_words;
pub mod clean;
mod context;
pub mod session;
pub mod spec;
pub mod time;
pub mod view;
pub mod words;

use prw_core::check::Place;
use prw_core::table::Registry;

/// The chats are swept after each check.
pub fn register(registry: &mut Registry) {
    registry.add_step(Place::After, session::sweep);
}

//! Chats: one chat part that any use drives by a spec in code. It gives each use its thread (in pr-watch.db), a
//! session of its own, the words that session says (`prw chat`), its talk with the sessions of its card
//! (`prw sessions <chat> ...`), the files and texts sent with a message (`attach`), the idle end, and the mirror of a
//! ticket's session in the Ticket chat. The uses are
//! the New ticket chat and the Ticket chat; the New ticket chat's draft is prw-newticket's.
pub mod api;
pub mod ask;
pub mod attach;
pub mod card;
pub mod card_words;
pub mod clean;
mod context;
pub mod mirror;
pub mod session;
pub mod spec;
pub mod store;
pub mod time;
pub mod view;
pub mod words;

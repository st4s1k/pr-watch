//! The New ticket chat's draft: kept in pr-watch.db, built by `prw ticket-draft`, shown by `GET /api/newticket/draft`, and
//! sent to Jira only by Create (a ticket) or Update (a change), each on your press after the preview.
pub mod api;
pub mod bodydiff;
pub mod card;
mod create;
mod draft;
mod error;
pub use error::Error;
mod plan;
pub mod words;

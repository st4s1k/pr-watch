//! The setup screens and Settings as HTML and CSS with htmx: minijinja templates (read from their folder while
//! developing, packed in a release), the live reload of the open page and the page's small memory.
mod routes;
mod sections;
mod templates;

pub use routes::{router, LIVE_STREAM};
pub use templates::{Source, Templates};

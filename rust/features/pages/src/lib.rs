//! The setup screens and Settings as HTML and CSS with htmx: minijinja templates (read from their folder while
//! developing, packed in a release), the live reload of the open page and the page's small memory.
mod claude;
mod jiralogin;
mod jirastatuses;
mod look;
mod presetedit;
mod presetform;
mod refsbox;
mod routes;
mod rules;
mod rulesview;
mod sections;
mod settings;
mod setup;
mod table;
mod templates;
mod tools;
mod usagechart;
mod usagenumbers;
mod values;
mod view;
mod yours;

pub use routes::{router, LIVE_STREAM};
pub use setup::{FirstCheck, Setup, Uninstall};
pub use templates::{Source, Templates};

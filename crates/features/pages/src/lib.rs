//! The setup screens and Settings as HTML and CSS with htmx: minijinja templates (read from their folder while
//! developing, packed in a release), the live reload of the open page and the page's small memory.
mod claude;
mod claudedefault;
mod custom;
mod docspage;
mod interval;
mod jiralogin;
mod jirastatuses;
mod look;
mod phone;
mod presetedit;
mod presetform;
mod refsbox;
mod repos;
mod reposearch;
mod routes;
mod rules;
mod rulesview;
mod screen;
mod sections;
mod settings;
mod setup;
mod table;
mod templates;
mod themes;
mod tip;
mod tools;
mod undoview;
mod usagechart;
mod usagenumbers;
mod values;
mod view;
mod yours;

pub use routes::{router, LIVE_STREAM};
pub use setup::{FirstCheck, PhoneState, PhoneSwitch, Setup, Uninstall};
pub use templates::{Source, Templates};

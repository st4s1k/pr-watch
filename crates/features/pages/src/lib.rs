//! The setup screens, Settings and the cards that moved (a session's screen, the My PRs band) as HTML and CSS with
//! htmx: minijinja templates (read from their folder while developing, packed in a release), the live reload of the
//! open page and the page's small memory.
mod cards;
mod claude;
mod claudedefault;
mod custom;
mod docspage;
mod error;
mod form;
mod interval;
mod jiralogin;
mod jirastatuses;
mod look;
mod mine;
mod phone;
mod presetedit;
mod presetform;
mod pressed;
mod refsbox;
mod repos;
mod reposearch;
mod rules;
mod rulesview;
mod screen;
pub mod sections;
mod settings;
mod setup;
mod sure;
pub use prw_settings::table;
mod templates;
mod themes;
mod tickets;
mod tools;
pub mod ui_kit;
mod undoview;
mod usagechart;
mod usagenumbers;
mod values;
mod view;
mod yours;

pub use cards::Cards;
pub use error::{Error, Handed};
pub use look::Pages;
pub use mine::Local;
pub use setup::{FirstCheck, PhoneState, PhoneSwitch, Setup, Status, Uninstall};
pub use templates::{Source, Templates};
pub use tickets::Tickets;

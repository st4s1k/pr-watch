//! The jira-ticket skill's words as `prw jira <word>`: fetch, root, sync, text, comment, qa, create, description,
//! transition, worklog, changes, attachments, render and login. None takes a site: it is config.json's `jira_site`. With no
//! login each says to run `prw jira login`. What a session may write is the guard's table (prw-guard). The call is
//! parsed in prw-core (`JiraWord`).
mod attachments;
mod changes;
mod comment;
mod create;
mod description;
mod export;
mod filing;
mod mention;
mod people;
mod qa;
mod render;
mod states;
mod status;
mod transition;
mod word;
mod worklog;
pub mod xml;

pub use comment::OWN;
pub use create::{copy_fields, create_value, markdown_to_adf};
pub use export::tickets_dir;
pub use people::Match;
pub use status::{comments, parent_of, status_text};
pub use transition::send as send_transition;
pub(crate) use word::open;
pub use word::{failure, run};

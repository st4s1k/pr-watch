//! Health: "am I healthy?" as one answer, green or one line per problem. GitHub's login per host and each repo, the
//! state folder's size, the config, the last check, the sessions and the errors that need you. A config that does not
//! parse gives only its own line.
mod claude;
mod flow;
mod github;
mod health;
mod lines;
mod local;
mod missed;
mod problem;
mod truth;

pub use health::{answer, check, Health, UpdateWarning};
pub use problem::Problem;

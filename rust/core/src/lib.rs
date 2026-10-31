//! prw-core: the only crate that touches the outside world. One module per outside thing; the features (crates of
//! their own) and the top (`prw`) reach the clock, the state folder, the logs and the db only through it.
pub mod checkouts;
pub mod clock;
pub mod daily;
pub mod door;
pub mod footer;
pub mod gh;
pub mod git;
pub mod home;
pub mod jira;
pub mod keep;
pub mod log;
pub mod machine;
pub mod macwait;
pub mod memory;
pub mod notify;
pub mod open;
pub mod paths;
pub mod plan;
pub mod power;
pub mod process;
pub mod session;
pub mod settings;
pub mod store;
pub mod table;
pub mod wire;

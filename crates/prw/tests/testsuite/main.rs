//! The one test program of `prw`: cargo links and macOS checks one program, not seventy. Each family of tests is one
//! file here. A new test goes in its family's file as a `mod <name> { }` block, a page test in `chrome.rs` (see
//! `code.rs` block `one_program`).
#![allow(clippy::disallowed_methods)] // tests run git, cargo and the fakes

mod common;

mod cards;
mod chat;
mod check_loop;
mod chrome;
mod code;
mod errors;
mod fix;
mod github;
mod guard;
mod health;
mod install;
mod jira;
mod merge;
mod newticket;
mod pages;
mod pr;
mod push;
mod reads;
mod rebase;
mod replies;
mod reviews;
mod serve;
mod sessions;
mod settings;
mod skills;
mod switch;
mod tickets;
mod updates;
mod usage;
mod writing;

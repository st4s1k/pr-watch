#![allow(clippy::disallowed_methods)]
#[path = "profile/allocs.rs"]
mod allocs;
#[path = "profile/clock.rs"]
mod clock;
mod common;
#[path = "profile/long.rs"]
mod long;
#[cfg(feature = "dev")]
#[path = "profile/measured.rs"]
mod measured;
#[path = "common/panelled.rs"]
mod panelled;
#[path = "profile/screen.rs"]
mod screen;

mod activity;
mod addrepo;
mod appearance;
mod blockedline;
mod budget;
mod cardpresses;
mod chat;
mod chatattach;
mod chatbox;
mod chatdraft;
mod chatentries;
mod chathead;
mod chatnohead;
mod chatpictures;
mod chatround;
mod chattabs;
mod chattext;
mod chatwidgets;
mod chipage;
mod claimedcard;
mod controls;
#[cfg(feature = "dev")]
mod devchat;
mod devchatbutton;
#[cfg(feature = "dev")]
mod devpanes;
mod dialogfoot;
#[cfg(target_os = "macos")]
mod dock;
mod docs;
mod draftbody;
mod draftfold;
mod drawlag;
mod editions;
mod errors;
mod fields;
mod folds;
mod frame;
mod frames;
mod history;
mod holdconditions;
mod icon;
mod iconbar;
mod keys;
mod liveline;
mod logdays;
mod logs;
mod longlist;
mod look;
mod mainci;
mod menubar;
mod merged;
mod minepictures;
mod minepress;
mod myprs;
mod mytickets;
mod narrow;
mod panelclose;
mod pending;
mod picturedialog;
#[cfg(feature = "dev")]
mod profile;
mod questions;
mod queue;
mod rebaseask;
mod rebasenow;
mod recent;
mod reviewgo;
mod reviews;
mod reviewsdid;
mod rowdetail;
mod rulelists;
mod rulestable;
mod said;
mod screenglyphs;
mod search;
mod sessions;
mod settings;
mod settingsrepos;
mod settingstools;
mod settingsuninstall;
mod sheets;
mod shell;
mod slottitle;
mod stages;
mod status;
mod ticketactions;
mod ticketasks;
mod ticketdetail;
mod topbar;
mod tray;
mod traypictures;
#[cfg(feature = "dev")]
mod uikit;
mod updatecheck;
mod updateline;
mod usage;
#[cfg(feature = "dev")]
mod usageline;
mod waitform;
mod waitruninchat;
mod wake;
mod welcome;
mod widthmatrix;
#[cfg(feature = "dev")]
mod windowhosts;

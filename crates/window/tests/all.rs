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
mod awake;
#[cfg(feature = "plus")]
mod blockedline;
mod budget;
mod cardlook;
#[cfg(feature = "plus")]
mod cardpresses;
#[cfg(feature = "plus")]
mod cardshape;
mod chat;
mod chataddress;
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
mod chattexts;
mod chatwidgets;
mod chipage;
#[cfg(feature = "plus")]
mod claimedcard;
mod claudeinstructions;
mod closemark;
#[cfg(feature = "plus")]
mod controls;
#[cfg(feature = "dev")]
mod devchat;
mod devchatbutton;
#[cfg(feature = "dev")]
mod devpanes;
mod dialogfoot;
mod dialogframe;
#[cfg(target_os = "macos")]
mod dock;
#[cfg(feature = "plus")]
mod docs;
mod draftbody;
mod draftfold;
mod drawlag;
mod editions;
mod errors;
mod fields;
mod foldbodylook;
mod folds;
mod frame;
mod frames;
mod freelater;
#[cfg(feature = "plus")]
mod headedges;
#[cfg(feature = "plus")]
mod history;
mod holdconditions;
mod icon;
mod iconbar;
mod keys;
mod lastread;
#[cfg(feature = "plus")]
mod liveline;
mod logdays;
mod logs;
mod longlist;
mod look;
mod mainci;
mod menubar;
mod merged;
mod mergedlook;
mod minepictures;
mod minepress;
#[cfg(feature = "plus")]
mod mineshape;
#[cfg(feature = "plus")]
mod myprs;
#[cfg(feature = "plus")]
mod mytickets;
mod narrow;
mod narrowwindow;
mod openeditor;
mod panelclose;
mod panelkept;
mod pending;
mod picturedialog;
#[cfg(feature = "plus")]
mod presses;
#[cfg(feature = "dev")]
mod profile;
#[cfg(feature = "plus")]
mod questions;
mod queue;
mod reading;
#[cfg(feature = "plus")]
mod rebaseask;
#[cfg(feature = "plus")]
mod rebasenow;
mod recent;
mod reviewgo;
mod reviews;
mod reviewsdid;
mod reviewslook;
#[cfg(feature = "plus")]
mod rowdetail;
mod rulelists;
mod rulestable;
mod said;
mod screenglyphs;
mod search;
mod sessions;
mod settings;
mod settingslook;
mod settingsrepos;
mod settingsrows;
mod settingsstale;
mod settingstools;
mod settingstypes;
mod settingsuninstall;
mod sheets;
mod shell;
mod slottitle;
#[cfg(feature = "plus")]
mod stages;
mod stagetags;
mod status;
mod terminal;
#[cfg(feature = "plus")]
mod ticketactions;
#[cfg(feature = "plus")]
mod ticketasks;
#[cfg(feature = "plus")]
mod ticketdetail;
mod ticketdetaillook;
mod ticketlook;
#[cfg(feature = "plus")]
mod ticketpictures;
mod tooltips;
mod topbar;
mod topmenus;
mod tray;
mod traypictures;
#[cfg(feature = "dev")]
mod uikit;
mod updatecheck;
mod updateline;
mod updatenews;
mod usage;
mod usagelayout;
#[cfg(feature = "dev")]
mod usageline;
#[cfg(feature = "plus")]
mod views;
mod waitform;
mod waitruninchat;
mod wake;
mod welcome;
mod widthmatrix;
mod widthplan;
#[cfg(feature = "dev")]
mod windowhosts;

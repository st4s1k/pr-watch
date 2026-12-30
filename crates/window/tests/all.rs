#![allow(clippy::disallowed_methods)]
#[path = "profile/allocs.rs"]
mod allocs;
#[path = "profile/clock.rs"]
mod clock;
mod common;
#[path = "profile/long.rs"]
mod long;
#[path = "common/panelled.rs"]
mod panelled;
#[path = "profile/screen.rs"]
mod screen;

#[cfg(feature = "plus")]
mod action_feedback;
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
mod chat_settings_ux;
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
mod cross_os_uninstall;
mod dialogfoot;
mod dialogframe;
#[cfg(target_os = "macos")]
mod dock;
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
mod keygates;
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
mod polish_settings;
#[cfg(feature = "plus")]
mod polish_views;
#[cfg(feature = "plus")]
mod presses;
mod providerrules;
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
mod slack;
mod slottitle;
#[cfg(target_os = "macos")]
mod smlogin;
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
mod updatecheck;
mod updateline;
mod updatenews;
mod usage;
mod usagelayout;
#[cfg(feature = "plus")]
mod views;
mod waitform;
mod waitruninchat;
mod wake;
mod welcome;
mod widthmatrix;
mod widthplan;

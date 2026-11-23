//! The egui window of PR Watch (DECISIONS "The desktop app is a Swift app today and moves to a Tauri window on Windows,
//! Linux and macOS", its Then of 2026-11-20). It reads state through `prw serve`, as the page does, and presses its buttons
//! there, and keeps none of its own, apart from the layout of its panes. Started by `prw window`.
pub mod accounts;
pub mod addrepo;
pub mod app;
pub mod ask;
pub mod bars;
pub mod bottom;
pub mod data;
pub mod detail;
pub mod fonts;
pub mod icon;
pub mod jirasettings;
pub mod keys;
pub mod keysettings;
pub mod layout;
pub mod list;
pub mod look;
pub mod myprs;
pub mod offer;
pub mod pane;
pub mod prw;
pub mod replies;
pub mod rowactions;
pub mod running;
pub mod search;
pub mod settings;
pub mod sidebar;
pub mod startask;
pub mod state;
pub mod ticketcard;
pub mod ticketlist;
pub mod ticketrow;
pub mod tickets;
pub mod uikit;
pub mod welcome;
pub mod window;

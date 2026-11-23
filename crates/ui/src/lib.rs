//! The shared egui toolkit (DECISIONS "The desktop app is a Swift app today and moves to a Tauri window on Windows,
//! Linux and macOS", its Then of 2026-11-20). It knows nothing of PR Watch's state: every part takes what it draws as
//! arguments. Every colour is in `theme`. The sizes are too, except the raw ones still listed in `KEPT` of
//! `crates/ui/tests/rules.rs`, which only fall.
pub mod area;
pub mod controls;
pub mod icons;
pub mod inline;
pub mod kit;
pub mod kitparts;
pub mod parts;
pub mod question;
pub mod spin;
pub mod stepbar;
pub mod tables;
pub mod theme;
pub mod themes;
pub mod usage;
pub mod weekchart;
pub mod widgets;

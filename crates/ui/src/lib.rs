//! The shared egui toolkit (DECISIONS "The desktop app is a Swift app today and moves to a Tauri window on Windows,
//! Linux and macOS", its Then of 2026-11-20). It knows nothing of PR Watch's state: every part takes what it draws as
//! arguments. Every colour is in `theme`. The sizes are too, except the raw ones still listed in `KEPT` of
//! `crates/ui/tests/rules.rs`, which only fall.
pub mod icons;
pub mod theme;
pub mod widgets;

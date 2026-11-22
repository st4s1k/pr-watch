// The window's actions and their keys: one table, read by every part (the maintainer, 2026-11-20). Part 13 of the move makes
// it editable. Cmd is for macOS, Ctrl for Windows and Linux: egui's `COMMAND` is the one that fits the system.
use eframe::egui::{Context, Key, KeyboardShortcut, Modifiers};

/// What a key can do in the window
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    /// Check everything now, as the page's Check now does
    CheckNow,
    /// Show the next tab of the tab group in use, wrapping round
    NextTab,
    /// Show the nth pane's tab, from 1
    Tab(u8),
}

/// Each action with its default key, each once
pub const KEYS: &[(Act, KeyboardShortcut)] = &[
    (
        Act::CheckNow,
        KeyboardShortcut::new(Modifiers::COMMAND, Key::R),
    ),
    (
        Act::NextTab,
        KeyboardShortcut::new(Modifiers::CTRL, Key::Tab),
    ),
    (
        Act::Tab(1),
        KeyboardShortcut::new(Modifiers::COMMAND, Key::Num1),
    ),
    (
        Act::Tab(2),
        KeyboardShortcut::new(Modifiers::COMMAND, Key::Num2),
    ),
    (
        Act::Tab(3),
        KeyboardShortcut::new(Modifiers::COMMAND, Key::Num3),
    ),
    (
        Act::Tab(4),
        KeyboardShortcut::new(Modifiers::COMMAND, Key::Num4),
    ),
    (
        Act::Tab(5),
        KeyboardShortcut::new(Modifiers::COMMAND, Key::Num5),
    ),
    (
        Act::Tab(6),
        KeyboardShortcut::new(Modifiers::COMMAND, Key::Num6),
    ),
    (
        Act::Tab(7),
        KeyboardShortcut::new(Modifiers::COMMAND, Key::Num7),
    ),
    (
        Act::Tab(8),
        KeyboardShortcut::new(Modifiers::COMMAND, Key::Num8),
    ),
    (
        Act::Tab(9),
        KeyboardShortcut::new(Modifiers::COMMAND, Key::Num9),
    ),
];

/// The table, read for one frame
pub struct Keys;

impl Keys {
    /// The actions whose key was pressed this frame; a key it names is used up, so no widget sees it
    pub fn pressed(ctx: &Context) -> Vec<Act> {
        ctx.input_mut(|input| {
            KEYS.iter()
                .filter(|(_, shortcut)| input.consume_shortcut(shortcut))
                .map(|(act, _)| *act)
                .collect()
        })
    }
}

// Shared option lists and parsers used by UI kit part fixtures.
use crate::icons::Icon;
use crate::theme::{board::Tone as BoardTone, Tone};

/// Named choice tables and parsers for UI kit settings
pub struct Choices;

impl Choices {
    pub const TONES: &[&str] = &["Plain", "Muted", "Blue", "Amber", "Green", "Red"];
    pub const BOARD_TONES: &[&str] = &["Plain", "Accent", "Good", "Warn", "Bad", "Vip", "Later"];
    pub const INTERVALS: &[&str] = &["1m", "5m", "15m"];
    pub const MARK_KINDS: &[&str] = &["Ring", "Diamond", "Hollow"];
    pub const SWATCH_KINDS: &[&str] = &["Line", "Dashed", "Dotted", "Band", "Ring"];
    pub const ICONS: &[&str] = &[
        "Repos",
        "PullRequest",
        "Tickets",
        "Activity",
        "Warning",
        "Gear",
        "Check",
        "Cross",
        "Refresh",
        "Pause",
        "Download",
    ];

    pub fn tone(name: &str) -> Tone {
        match name {
            "Muted" => Tone::Muted,
            "Blue" => Tone::Blue,
            "Amber" => Tone::Amber,
            "Green" => Tone::Green,
            "Red" => Tone::Red,
            _ => Tone::Plain,
        }
    }

    pub fn board_tone(name: &str) -> BoardTone {
        match name {
            "Accent" => BoardTone::Accent,
            "Good" => BoardTone::Good,
            "Warn" => BoardTone::Warn,
            "Bad" => BoardTone::Bad,
            "Vip" => BoardTone::Vip,
            "Later" => BoardTone::Later,
            _ => BoardTone::Plain,
        }
    }

    pub fn icon(name: &str) -> Icon {
        match name {
            "PullRequest" => Icon::PullRequest,
            "Tickets" => Icon::Tickets,
            "Activity" => Icon::Activity,
            "Warning" => Icon::Warning,
            "Gear" => Icon::Gear,
            "Check" => Icon::Check,
            "Cross" => Icon::Cross,
            "Refresh" => Icon::Refresh,
            "Pause" => Icon::Pause,
            "Download" => Icon::Download,
            _ => Icon::Repos,
        }
    }
}

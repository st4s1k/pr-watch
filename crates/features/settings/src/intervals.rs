//! The presets of an interval field, by its kind (`table::Kind::Time`): the names Settings lists and their hover words.
//! config.json keeps seconds. Both Settings screens read them from here, so the lists never differ.

/// (seconds, name in the list, hover words)
pub type Preset = (i64, &'static str, &'static str);

const CHECK: &[Preset] = &[
    (0, "Manual", "Manual: checks only when you press Check now"),
    (60, "1 min", "1 min between checks"),
    (300, "5 min", "5 min between checks"),
    (900, "15 min", "15 min between checks"),
    (1800, "30 min", "30 min between checks"),
    (3600, "1 h", "1 h between checks"),
];
const AFTER: &[Preset] = &[
    (0, "Manual", "Manual: after hours only Check now checks"),
    (60, "1 min", "1 min between checks"),
    (300, "5 min", "5 min between checks"),
    (900, "15 min", "15 min between checks"),
    (1800, "30 min", "30 min between checks"),
    (3600, "1 h", "1 h between checks"),
];
const WAIT: &[Preset] = &[
    (0, "Off", "Off: always smallest first"),
    (300, "5 min", "After 5 minutes"),
    (900, "15 min", "After 15 minutes"),
    (1800, "30 min", "After 30 minutes"),
    (3600, "1 h", "After an hour"),
];
const UPDATE: &[Preset] = &[
    (
        0,
        "Off",
        "Off: no look by itself; Check for updates still works",
    ),
    (300, "5 min", "Every 5 minutes"),
    (1800, "30 min", "Every 30 minutes"),
    (3600, "1 h", "Every hour"),
    (21600, "6 h", "Every 6 hours"),
    (86400, "1 day", "Once a day"),
];
const MERGED: &[Preset] = &[
    (0, "Off", "Off: a PR leaves the page the moment it merges"),
    (3600, "1 h", "For an hour"),
    (21600, "6 h", "For 6 hours"),
    (43200, "12 h", "For 12 hours"),
    (86400, "1 day", "For a day"),
    (259200, "3 days", "For 3 days"),
    (604800, "1 week", "For a week"),
];

/// The interval fields' lists.
pub struct Intervals;

impl Intervals {
    /// The presets of `kind` (`check`, `after`, `wait`, `update`; any other is the merged list).
    pub fn presets(kind: &str) -> &'static [Preset] {
        match kind {
            "check" => CHECK,
            "after" => AFTER,
            "wait" => WAIT,
            "update" => UPDATE,
            _ => MERGED,
        }
    }
}

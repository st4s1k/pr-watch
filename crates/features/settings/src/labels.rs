//! The names of Settings' 14 sections in their order, by key: what Undo last save's list calls the place of a setting.
//! The pages' `SECTIONS` holds the same keys and names with their docs pages (a test of theirs keeps the two equal).

/// The sections' names.
pub struct Labels;

impl Labels {
    /// (key, name), in the order Settings lists them.
    pub const ALL: [(&'static str, &'static str); 14] = [
        ("general", "General"),
        ("github", "GitHub"),
        ("checking", "Checking"),
        ("automation", "Automation"),
        ("reviews", "Reviews"),
        ("usage", "Usage"),
        ("mine", "My PRs"),
        ("tickets", "Tickets"),
        ("repos", "Repos & rules"),
        ("jira", "Jira"),
        ("updates", "Updates"),
        ("claude", "Claude Code"),
        ("phone", "Phone"),
        ("advanced", "Advanced"),
    ];

    /// The name of the section `key`, "Settings" for none.
    pub fn of(key: &str) -> &'static str {
        Self::ALL
            .iter()
            .find(|(kept, _)| *kept == key)
            .map_or("Settings", |(_, name)| name)
    }

    /// Where the section named `name` stands in the order, past the last for none.
    pub fn position(name: &str) -> usize {
        Self::ALL
            .iter()
            .position(|(_, kept)| *kept == name)
            .unwrap_or(Self::ALL.len())
    }
}

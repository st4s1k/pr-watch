//! Settings' 14 sections in their order (DECISIONS "The first run is one screen, two when something blocks, and Settings
//! holds the rest"). What each shows is the table's (`table.rs`).

pub struct Section {
    pub key: &'static str,
    pub label: &'static str,
    /// What the section is for, under its name.
    pub about: &'static str,
}

impl Section {
    /// Its docs page's folder, the More link of its "?" tooltips: most are named by their key.
    pub fn doc(&self) -> String {
        let folder = match self.key {
            "mine" => "my-prs",
            "repos" => "repos-and-rules",
            "claude" => "claude-code",
            key => key,
        };
        format!("configuration/{folder}")
    }
}

const fn section(key: &'static str, label: &'static str, about: &'static str) -> Section {
    Section { key, label, about }
}

pub const SECTIONS: [Section; 14] = [
    section(
        "general",
        "General",
        "Your name on this page, and how it looks.",
    ),
    section(
        "github",
        "GitHub",
        "Your GitHub host and login, and whether PR Watch can read each repo.",
    ),
    section(
        "checking",
        "Checking",
        "How often PR Watch looks at GitHub, and when it tells you.",
    ),
    section(
        "automation",
        "Automation",
        "What PR Watch does by itself, in the order it happens. Turn off a step to do it by hand.",
    ),
    section(
        "reviews",
        "Reviews",
        "What a review may do, its limits, and the model per kind of session.",
    ),
    section(
        "usage",
        "Usage",
        "How much of your Claude plan PR Watch uses. Your own sessions are never held.",
    ),
    section("mine", "My PRs", "How Merge merges your PRs."),
    section(
        "tickets",
        "Tickets",
        "The Jira moves, testing statuses and how many sessions work at once.",
    ),
    section(
        "repos",
        "Repos & rules",
        "The repos you watch, the ones reviews read for decisions and contracts, and your groups.",
    ),
    section(
        "jira",
        "Jira",
        "Where Claude reads your Jira tickets and keeps its notes on them.",
    ),
    section(
        "updates",
        "Updates",
        "How new releases of PR Watch come in.",
    ),
    section(
        "claude",
        "Claude Code",
        "How Claude works for you: your instructions, and what a session you open yourself gets.",
    ),
    section(
        "phone",
        "Phone",
        "Your PRs and their buttons on your phone, on the same Wi-Fi.",
    ),
    section("advanced", "Advanced", "Nobody needs these day to day."),
];

pub fn find(key: &str) -> Option<&'static Section> {
    SECTIONS.iter().find(|section| section.key == key)
}

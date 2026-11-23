//! Settings' 14 sections in their order (DECISIONS "The first run is one screen, two when something blocks, and Settings
//! holds the rest"). What each shows is the table's (`table.rs`).

use crate::docspage::DocsPage;

pub struct Section {
    pub key: &'static str,
    pub label: &'static str,
    /// What the section is for, under its name.
    pub about: &'static str,
    /// Its docs page's folder under docs/configuration.
    folder: &'static str,
    /// That page, compiled in: where a field's More reads the rest of its help.
    pub docs: DocsPage,
}

impl Section {
    /// Its docs page's folder, where the More link of its "?" tooltip goes.
    pub fn doc(&self) -> String {
        format!("configuration/{}", self.folder)
    }
}

/// A section and its docs page (`docs/configuration/<folder>/README.md`).
macro_rules! section {
    ($key:literal, $label:literal, $about:literal, $folder:literal) => {
        Section {
            key: $key,
            label: $label,
            about: $about,
            folder: $folder,
            docs: DocsPage(include_str!(concat!(
                "../../../../docs/configuration/",
                $folder,
                "/README.md"
            ))),
        }
    };
}

pub const SECTIONS: [Section; 14] = [
    section!(
        "general",
        "General",
        "Your dashboard's name, how PR Watch looks, and how long merged PRs and logs stay.",
        "general"
    ),
    section!(
        "github",
        "GitHub",
        "Your GitHub host and login, and whether PR Watch can read each repo.",
        "github"
    ),
    section!(
        "checking",
        "Checking",
        "How often PR Watch looks at GitHub, and when it tells you.",
        "checking"
    ),
    section!(
        "automation",
        "Automation",
        "What PR Watch does by itself, in the order it happens. Turn off a step to do it by hand.",
        "automation"
    ),
    section!(
        "reviews",
        "Reviews",
        "What a review may do, its limits, and the model per kind of session. Automation turns reviews on and off.",
        "reviews"
    ),
    section!(
        "usage",
        "Usage",
        "How much of your Claude plan PR Watch uses. Your own sessions are never held.",
        "usage"
    ),
    section!(
        "mine",
        "My PRs",
        "How Auto-merge merges your PRs. The switches for your PRs are in Automation.",
        "my-prs"
    ),
    section!(
        "tickets",
        "Tickets",
        "The Jira moves, testing statuses and how many sessions work at once. The ticket switches are in Automation.",
        "tickets"
    ),
    section!(
        "repos",
        "Repos & rules",
        "The repos you watch, the rules for how their PRs are reviewed, your groups, and the repos reviews read for decisions and contracts.",
        "repos-and-rules"
    ),
    section!(
        "jira",
        "Jira",
        "Your Jira site and login. My tickets, the ticket switches and a review that reads a PR's ticket need them.",
        "jira"
    ),
    section!(
        "updates",
        "Updates",
        "How new releases of PR Watch come in.",
        "updates"
    ),
    section!(
        "claude",
        "Claude Code",
        "The skills Claude works with, what a session you open yourself gets, and your instructions for PR Watch's sessions on your tickets.",
        "claude-code"
    ),
    section!(
        "phone",
        "Phone",
        "Your PRs and their buttons on your phone, on the same Wi-Fi.",
        "phone"
    ),
    section!(
        "advanced",
        "Advanced",
        "For a copy of PR Watch run from a git clone. Nobody needs it day to day.",
        "advanced"
    ),
];

pub fn find(key: &str) -> Option<&'static Section> {
    SECTIONS.iter().find(|section| section.key == key)
}

#[cfg(test)]
#[path = "tests/sections.rs"]
mod tests;

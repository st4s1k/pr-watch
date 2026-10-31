//! Settings' 14 sections in their order, each with the names it shows first and the names under its Advanced fold
//! (DECISIONS "The first run is one screen, two when something blocks, and Settings holds the rest").

pub struct Section {
    pub key: &'static str,
    pub label: &'static str,
    /// What a new user changes.
    pub first: &'static [&'static str],
    /// Under the Advanced fold, closed at first.
    pub advanced: &'static [&'static str],
}

pub const SECTIONS: [Section; 14] = [
    Section {
        key: "general",
        label: "General",
        first: &["Theme", "Reduce animations"],
        advanced: &["Title", "Merged PRs stay for", "Keep logs for"],
    },
    Section {
        key: "github",
        label: "GitHub",
        first: &["Host", "Your login", "Check GitHub access"],
        advanced: &[],
    },
    Section {
        key: "checking",
        label: "Checking",
        first: &["Check PRs every", "Notifications", "Working hours"],
        advanced: &["Outside the hours", "Still failing after"],
    },
    Section {
        key: "automation",
        label: "Automation",
        first: &[
            "Private review",
            "Auto-fix",
            "Auto-push",
            "Auto-rebase",
            "Auto-merge",
            "Automatic review",
            "Approve when clear",
        ],
        advanced: &[
            "Ask for reviewers",
            "Post every reply",
            "Ask again after fixes",
            "Solve conflicts by itself",
            "Suggest conflict fixes",
            "Look into failing checks",
        ],
    },
    Section {
        key: "reviews",
        label: "Reviews",
        first: &[
            "What a review may do",
            "Auto review up to (lines)",
            "Auto reviews per day",
        ],
        advanced: &[
            "Wait while the author answers",
            "Goes first after waiting",
            "PR review workers",
            "My PRs workers",
            "When every worker is busy",
            "Review in the background",
            "Time limit per pass",
            "Open for questions",
            "Model per review",
        ],
    },
    Section {
        key: "usage",
        label: "Usage",
        first: &[
            "Read my plan's usage",
            "PR Watch may use",
            "Stop PR Watch when I'm at",
        ],
        advanced: &["Resume and its gap"],
    },
    Section {
        key: "mine",
        label: "My PRs",
        first: &["Merge my PRs with"],
        advanced: &[],
    },
    Section {
        key: "tickets",
        label: "Tickets",
        first: &["Jira moves"],
        advanced: &[
            "Testing statuses",
            "Sessions at once",
            "Remind after",
            "Start in my session",
        ],
    },
    Section {
        key: "repos",
        label: "Repos & rules",
        first: &[
            "Repos",
            "Team presets",
            "Rules",
            "Effective settings",
            "Groups",
        ],
        advanced: &["Reference repos"],
    },
    Section {
        key: "jira",
        label: "Jira",
        first: &["Site", "Work email", "API token", "Jira team"],
        advanced: &["Tickets folder"],
    },
    Section {
        key: "updates",
        label: "Updates",
        first: &["Install updates automatically"],
        advanced: &["Beta updates", "Show What's new", "Look for updates every"],
    },
    Section {
        key: "claude",
        label: "Claude Code",
        first: &[
            "Review skills",
            "Show waiting PRs when you start Claude",
            "Ticket-workflow skill",
            "Ticket board",
        ],
        advanced: &["Your instructions", "Permission rules"],
    },
    Section {
        key: "phone",
        label: "Phone",
        first: &["Open on your phone"],
        advanced: &[],
    },
    Section {
        key: "advanced",
        label: "Advanced",
        first: &["Update from branch"],
        advanced: &[],
    },
];

pub fn find(key: &str) -> Option<&'static Section> {
    SECTIONS.iter().find(|section| section.key == key)
}

//! The switches the page, the panel and the words flip in config.json: each one's key and name once. A repo's switch
//! is on unless turned off there (the key is not written when on).

pub struct Switch {
    /// What the page and the words call it (`auto-fix` of `auto-fix-on`).
    pub id: &'static str,
    pub path: &'static [&'static str],
    pub name: &'static str,
    /// What it gives when turned on, in one sentence.
    pub short: &'static str,
}

pub const SWITCHES: [Switch; 10] = [
    Switch {
        id: "auto-review",
        path: &["auto_review", "on"],
        name: "Automatic review",
        short: "A new PR or push of a teammate's gets a review by itself.",
    },
    Switch {
        id: "notify",
        path: &["notifications", "on"],
        name: "Notifications",
        short: "",
    },
    Switch {
        id: "auto-rebase",
        path: &["auto_rebase", "on"],
        name: "Auto-rebase",
        short: "A PR that falls behind main is rebased and pushed.",
    },
    Switch {
        id: "mine-review",
        path: &["auto_review", "mine", "on"],
        name: "Private review",
        short: "Each new PR and push of yours gets a private review.",
    },
    Switch {
        id: "auto-fix",
        path: &["auto_fix", "on"],
        name: "Auto-fix",
        short: "Findings, comments and failing checks go to the PR's session to fix.",
    },
    Switch {
        id: "auto-push",
        path: &["auto_push", "on"],
        name: "Auto-push",
        short: "The fixes go up once the review has read them.",
    },
    Switch {
        id: "auto-merge",
        path: &["auto_merge", "on"],
        name: "Auto-merge",
        short: "An approved PR with green checks and nothing open is merged.",
    },
    Switch {
        id: "ticket-plan",
        path: &["tickets", "auto_plan"],
        name: "Plan by itself",
        short: "Your To Do tickets get a session that writes a plan.",
    },
    Switch {
        id: "ticket-build",
        path: &["tickets", "auto_build"],
        name: "Build by itself",
        short: "A ready plan is built, with a test per criterion and a PR.",
    },
    Switch {
        id: "ticket-full",
        path: &["tickets", "auto_full"],
        name: "Fully automatic",
        short: "Started tickets' PRs get Auto-fix and Auto-push; their Jira moves ask nothing.",
    },
];

impl Switch {
    pub fn find(id: &str) -> Option<&'static Switch> {
        SWITCHES.iter().find(|switch| switch.id == id)
    }

    /// A word `<id>-on` or `<id>-off`: the switch and which way.
    pub fn of_word(word: &str) -> Option<(&'static Switch, bool)> {
        let (id, way) = word.rsplit_once('-')?;
        Some((
            Self::find(id)?,
            match way {
                "on" => true,
                "off" => false,
                _ => return None,
            },
        ))
    }
}

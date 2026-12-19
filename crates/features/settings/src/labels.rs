#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Redirect {
    pub section: &'static str,
    pub fold: Option<&'static str>,
}

pub struct Labels;

impl Labels {
    pub const ALL: [(&'static str, &'static str); 8] = [
        ("general", "General"),
        ("accounts", "Accounts"),
        ("repos", "Repos & rules"),
        ("reviews", "Reviews"),
        ("mine", "My PRs"),
        ("tickets", "Tickets"),
        ("claude", "AI provider"),
        ("shortcuts", "Shortcuts"),
    ];

    pub const BASE: [(&'static str, &'static str); 6] = [
        ("general", "General"),
        ("accounts", "Accounts"),
        ("repos", "Repos & rules"),
        ("reviews", "Reviews"),
        ("claude", "AI provider"),
        ("shortcuts", "Shortcuts"),
    ];

    pub fn resolve(key: &str) -> Option<Redirect> {
        let redirect = match key {
            "general" | "checking" | "updates" | "appearance" => Redirect {
                section: "general",
                fold: None,
            },
            "advanced" => Redirect {
                section: "general",
                fold: Some("advanced"),
            },
            "accounts" | "github" | "jira" => Redirect {
                section: "accounts",
                fold: None,
            },
            "repos" => Redirect {
                section: "repos",
                fold: None,
            },
            "reviews" | "automation" => Redirect {
                section: "reviews",
                fold: None,
            },
            "mine" => Redirect {
                section: "mine",
                fold: None,
            },
            "tickets" => Redirect {
                section: "tickets",
                fold: None,
            },
            "claude" => Redirect {
                section: "claude",
                fold: None,
            },
            "models" => Redirect {
                section: "claude",
                fold: Some("Model per kind"),
            },
            "shortcuts" => Redirect {
                section: "shortcuts",
                fold: None,
            },
            _ => return None,
        };
        Some(redirect)
    }

    pub fn of(key: &str) -> &'static str {
        if key == "usage" {
            return "Usage";
        }
        let target = Self::resolve(key).map_or(key, |r| r.section);
        Self::ALL
            .iter()
            .find(|(kept, _)| *kept == target)
            .map_or("Settings", |(_, name)| name)
    }

    pub fn position(name: &str) -> usize {
        Self::ALL
            .iter()
            .position(|(_, kept)| *kept == name)
            .unwrap_or(Self::ALL.len())
    }
}

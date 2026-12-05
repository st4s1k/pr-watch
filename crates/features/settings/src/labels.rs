pub struct Labels;

impl Labels {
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
        ("claude", "AI provider"),
        ("phone", "Phone"),
        ("advanced", "Advanced"),
    ];

    pub fn of(key: &str) -> &'static str {
        Self::ALL
            .iter()
            .find(|(kept, _)| *kept == key)
            .map_or("Settings", |(_, name)| name)
    }

    pub fn position(name: &str) -> usize {
        Self::ALL
            .iter()
            .position(|(_, kept)| *kept == name)
            .unwrap_or(Self::ALL.len())
    }
}

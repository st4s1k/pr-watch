const WORDS: [(&str, &str, &str, &str); 5] = [
    ("git", "git is not installed", "Install git", ""),
    ("login", "GitHub: not signed in", "Sign in to GitHub", ""),
    (
        "claude",
        "Claude Code is not installed",
        "Install Claude Code",
        "Optional: needed when Sessions run on is Claude Code.",
    ),
    (
        "agy",
        "Antigravity is not installed",
        "Install Antigravity",
        "Optional: needed when Sessions run on is Antigravity.",
    ),
    (
        "docker",
        "Docker is not installed",
        "Install Docker",
        "Optional: some reviews run extra checks in it.",
    ),
];

pub struct Before;

impl Before {
    pub(crate) fn words(key: &str) -> (&'static str, &'static str, &'static str) {
        WORDS
            .iter()
            .find(|(known, ..)| *known == key)
            .map_or(("", "", ""), |(_, title, button, note)| {
                (*title, *button, *note)
            })
    }
}

pub struct DevBug;

const TOOLS_ROOTS: [&str; 7] = [
    "dev/",
    ".claude/",
    "board-window/",
    "devboard/",
    "settle-mod/",
    "specs/",
    "state/",
];
const RECORDS: [&str; 2] = ["docs/development/", "decisions/"];
const AFTER_FILES: [&str; 11] = [
    "Gain:",
    "Follows:",
    "Confirmed:",
    "Queued:",
    "Pinned:",
    "Placed:",
    "Needs:",
    "Waits:",
    "Topic:",
    "Valuable:",
    "Why:",
];

impl DevBug {
    pub fn files_words(text: &str) -> impl Iterator<Item = &str> {
        let mut listed = false;
        text.lines()
            .map(str::trim)
            .filter(move |line| {
                let start = line.trim_start_matches('*');
                listed = !line.is_empty()
                    && (start.starts_with("Files.")
                        || start.starts_with("Files:")
                        || (listed && !AFTER_FILES.iter().any(|f| start.starts_with(f))));
                listed
            })
            .flat_map(|line| {
                line.split(|c: char| !(c.is_ascii_alphanumeric() || "_./-".contains(c)))
            })
            .map(|word| word.trim_end_matches('.').trim_start_matches("./"))
    }

    pub fn is(text: &str) -> bool {
        let mut paths = Self::files_words(text)
            .map(|word| word.trim_start_matches("../"))
            .filter(|word| word.contains('/'))
            .filter(|word| !RECORDS.iter().any(|r| word.starts_with(r)))
            .peekable();
        paths.peek().is_some() && paths.all(|word| TOOLS_ROOTS.iter().any(|r| word.starts_with(r)))
    }
}

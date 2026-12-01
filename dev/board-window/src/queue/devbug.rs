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

impl DevBug {
    pub fn is(text: &str) -> bool {
        let mut listed = false;
        let mut paths = text
            .lines()
            .map(str::trim)
            .filter(|line| {
                let start = line.trim_start_matches('*');
                listed = !line.is_empty()
                    && (listed || start.starts_with("Files.") || start.starts_with("Files:"));
                listed
            })
            .flat_map(|line| {
                line.split(|c: char| !(c.is_ascii_alphanumeric() || "_./-".contains(c)))
            })
            .map(|word| word.trim_end_matches('.').trim_start_matches("./"))
            .map(|word| word.trim_start_matches("../"))
            .filter(|word| word.contains('/'))
            .filter(|word| !RECORDS.iter().any(|r| word.starts_with(r)))
            .peekable();
        paths.peek().is_some() && paths.all(|word| TOOLS_ROOTS.iter().any(|r| word.starts_with(r)))
    }
}

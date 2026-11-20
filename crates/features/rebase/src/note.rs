//! The one short comment on a PR after PR Watch pushed its rebase: what it is on and why, the heads, whether the changes
//! moved and the check when one ran; nothing about PR Watch or its settings.
use prw_push::rangediff::Compared;

/// The files the comment names at most, then "and N more".
const FILES: usize = 5;

/// The first line of the note: hidden on GitHub, it tells PR Watch which of the PR's notes are rebase notes, so only the
/// newest stays shown. It is not a footer: it shows nothing.
pub const MARKER: &str = "<!-- pr-watch:rebase -->";

/// Why the PR moved.
pub enum Why {
    /// Onto the base's new head.
    Main,
    /// The PR under it merged.
    Merged(u64),
    /// The PR under it squash-merged and the PR was on main already: its base was not changed.
    Squashed(u64),
    /// The PR under it was rebased: onto that one's new head.
    Moved(u64),
}

impl Why {
    fn short(sha: &str) -> &str {
        sha.get(..7).unwrap_or(sha)
    }

    /// What the rebase did, in a sentence: the base and its head `onto`, the PR's head `was` and `now`.
    pub fn words(&self, base: &str, onto: &str, was: &str, now: &str) -> String {
        let (onto, was, now) = (Self::short(onto), Self::short(was), Self::short(now));
        match self {
            Why::Merged(number) | Why::Squashed(number) => {
                format!("#{number} merged; rebased on {base} `{onto}`: new head {now} (was {was}).")
            }
            Why::Moved(number) => {
                format!("Rebased on #{number} `{onto}`: new head {now} (was {was}).")
            }
            Why::Main => format!("Rebased on {base} {onto}: new head {now} (was {was})."),
        }
    }

    /// `text` as inline code, its fence longer than any run of backticks in it.
    fn code(text: &str) -> String {
        let longest = text
            .split(|c| c != '`')
            .map(str::len)
            .max()
            .unwrap_or_default();
        let fence = "`".repeat(longest + 1);
        if longest == 0 {
            format!("{fence}{text}{fence}")
        } else {
            format!("{fence} {text} {fence}")
        }
    }

    /// In plain words, whether the PR's own changes moved with the rebase.
    pub fn patches(&self, compared: &Compared) -> String {
        match (compared.same, compared.files.as_slice()) {
            (Some(true), _) if matches!(self, Why::Main) => {
                "The changes are the same; only the base moved.".into()
            }
            (Some(true), _) => "This PR's diff is unchanged.".into(),
            (None, _) => "The changes could not be compared with the ones before the rebase: \
                worth a second look."
                .into(),
            (Some(false), []) => "The rebase changed the patches: worth a second look.".into(),
            (Some(false), files) => {
                let named: Vec<String> = files
                    .iter()
                    .take(FILES)
                    .map(|file| Self::code(file))
                    .collect();
                let more = files.len().saturating_sub(FILES);
                let more = if more > 0 {
                    format!(" and {more} more")
                } else {
                    String::new()
                };
                format!(
                    "The rebase changed the patches in {}{more}: worth a second look.",
                    named.join(", ")
                )
            }
        }
    }

    /// The line the PR's ticket's session hears: what the PR moved onto, its new head and the patches word.
    pub fn session_line(
        &self,
        key: &str,
        base: &str,
        onto: &str,
        now: &str,
        compared: &Compared,
    ) -> String {
        let (onto, now) = (Self::short(onto), Self::short(now));
        let moved = match self {
            Why::Merged(number) => {
                format!("#{number} merged: base set to {base}, rebased onto {onto}")
            }
            Why::Squashed(number) => format!("#{number} merged: rebased onto {base} {onto}"),
            Why::Moved(number) => format!("rebased onto #{number} {onto}"),
            Why::Main => format!("rebased onto {base} {onto}"),
        };
        let patches = match (compared.same, compared.files.as_slice()) {
            (Some(true), _) => "patches unchanged".to_string(),
            (None, _) => "patches not compared".to_string(),
            (Some(false), []) => "patches changed".to_string(),
            (Some(false), files) => format!("patches changed in {}", files.join(", ")),
        };
        format!("PR Watch: {key} {moved}, new head {now}, {patches}")
    }

    /// The comment's text: the marker, the words, whether the patches moved, and `check` (the repo's check command) when it
    /// ran and passed.
    pub fn text(words: &str, patches: &str, check: &str) -> String {
        let after = if check.is_empty() {
            String::new()
        } else {
            format!("\n{} passed after the rebase.", Self::code(check))
        };
        format!("{MARKER}\n{words}\n{patches}{after}")
    }
}

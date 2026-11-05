//! The one short comment on a PR after PR Watch pushed its rebase: what it is on and why, and the heads; nothing about
//! PR Watch or its settings. Whether the changes moved is said once the patches are compared (item part 3).

/// The first line of the note: hidden on GitHub, it tells PR Watch which of the PR's notes are rebase notes, so only the
/// newest stays shown. It is not a footer: it shows nothing.
pub const MARKER: &str = "<!-- pr-watch:rebase -->";

/// Why the PR moved.
pub enum Why {
    /// Onto the base's new head.
    Main,
    /// The PR under it merged.
    Merged(u64),
    /// The PR under it was rebased: onto that one's new head.
    Moved(u64),
}

fn short(sha: &str) -> &str {
    sha.get(..7).unwrap_or(sha)
}

/// The comment's text: the base and its head `onto`, the PR's head `was` and `now`.
pub fn text(why: &Why, base: &str, (onto, was, now): (&str, &str, &str)) -> String {
    let (onto, was, now) = (short(onto), short(was), short(now));
    let words = match why {
        Why::Merged(number) => {
            format!("#{number} merged; rebased on {base} `{onto}`: new head {now} (was {was}).")
        }
        Why::Moved(number) => format!("Rebased on #{number} `{onto}`: new head {now} (was {was})."),
        Why::Main => format!("Rebased on {base} {onto}: new head {now} (was {was})."),
    };
    format!("{MARKER}\n{words}")
}

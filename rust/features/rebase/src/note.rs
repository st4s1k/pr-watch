//! The one short comment on a PR after PR Watch pushed its rebase: what it is on and why, and the heads; nothing about
//! PR Watch or its settings. Whether the changes moved is said once the patches are compared (item part 3).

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
    match why {
        Why::Merged(number) => {
            format!("#{number} merged; rebased on {base} `{onto}`: new head {now} (was {was}).")
        }
        Why::Moved(number) => format!("Rebased on #{number} `{onto}`: new head {now} (was {was})."),
        Why::Main => format!("Rebased on {base} {onto}: new head {now} (was {was})."),
    }
}

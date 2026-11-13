//! The list of a review lock: the six steps as a numbered list in an open fold, from step 1. Each item has the step's
//! name and what it does; a skipped step says why. Ticket adds two lines under its item while it ran or waits: what it
//! reads, and the reference repos with their commits. Plain Markdown, no math: GitHub's math refuses some macros.
use crate::lock::STEPS;
use crate::lockqa::{plain, Source};
use prw_settings::refs::Kind;

/// What each step does, by step.
const HOW: [&str; 6] = [
    "holds the merge while the review runs.",
    "reads the story and its criteria, and writes the questions this change must answer.",
    "reads every changed file at the PR head and adds the questions the change raises.",
    "answers each question from the code, searches the rest, and tries to disprove each problem before saying it.",
    "posts one comment per problem, on its line, with a fix.",
    "gives its verdict, says what it did not check, and takes the lock off.",
];
/// The step (from 1) whose two lines name what it reads.
const TICKET: usize = 2;
const READS: &str = "Reads decision records, contracts and library code the change touches, and sibling services for house style.";
const NO_REPOS: &str = "No reference repos set; reads sibling services for house style.";

/// "architecture at [a1b2c3d](link)"; a failed fetch says so, and which commit it reads when it has one. No link
/// without a GitHub address.
fn source_words(repo: &Source) -> String {
    let (name, sha) = (plain(&repo.name), &repo.sha[..repo.sha.len().min(7)]);
    let (join, read) = match repo.kind {
        Kind::Git => (
            "at ",
            match &repo.web {
                Some(web) if !sha.is_empty() => format!("[{sha}]({web}/commit/{})", repo.sha),
                _ => sha.to_string(),
            },
        ),
        Kind::Docs => ("", format!("{} {sha}", Kind::Docs.word())),
    };
    match &repo.error {
        Some(error) if sha.is_empty() => format!("{name} not fetched ({})", plain(error)),
        Some(error) => format!("{name} not fetched ({}), reads {read}", plain(error)),
        None if sha.is_empty() => format!("{name} not fetched"),
        None => format!("{name} {join}{read}"),
    }
}

fn ticket_lines(repos: &[Source]) -> Vec<String> {
    let mut lines = vec![format!("   {READS}")];
    if repos.is_empty() {
        lines.push(format!("   {NO_REPOS}"));
    } else {
        lines.push("   Reference repos, at their latest main:".into());
        lines.extend(
            repos
                .iter()
                .map(|repo| format!("   - {}", source_words(repo))),
        );
    }
    lines
}

/// The fold of the six steps as a numbered list, open when `open`. `states[i]` is step i+1's (state, why): done, now, waits, next or
/// skipped.
pub(crate) fn how(states: &[(&str, Option<&str>)], repos: &[Source], open: bool) -> String {
    let mut lines = Vec::new();
    for (at, (state, why)) in states.iter().enumerate() {
        let (number, name) = (at + 1, STEPS[at]);
        lines.push(match (*state, why) {
            ("skipped", Some(why)) => format!("{number}. **{name}** · skipped ({}).", plain(why)),
            ("skipped", None) => format!("{number}. **{name}** · skipped."),
            _ => format!("{number}. **{name}** · {}", HOW[at]),
        });
        if number == TICKET && ["done", "now", "waits"].contains(state) {
            lines.extend(ticket_lines(repos));
        }
    }
    let tag = if open { "<details open>" } else { "<details>" };
    format!(
        "{tag}<summary><b>How this review works</b></summary>\n\n{}\n\n</details>",
        lines.join("\n")
    )
}

#[cfg(test)]
#[path = "tests/lockrows.rs"]
mod tests;

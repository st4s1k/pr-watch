//! The rows of a review lock: one line per step, from step 1. Each has the step's bar in its state's colour, its name
//! and what it does; a skipped step says why. Ticket adds two lines while it ran or waits: what it reads, and the
//! reference repos with their commits. GitHub strips inline SVG and data: images but draws math, and `\color` works in
//! it; a newline in a comment is a break (DECISIONS: GitHub breaks lines in comments).
use crate::lock::STEPS;
use crate::lockqa::{plain, Source};

const COLOURS: [(&str, &str); 5] = [
    ("done", "#2da44e"),
    ("now", "#0969da"),
    ("waits", "#bf8700"),
    ("next", "#8c959f"),
    ("skipped", "#8c959f"),
];
/// Short, so a row's words start close to its bar.
const BAR: &str = "\\rule{32px}{6px}";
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

fn colour(state: &str) -> &'static str {
    COLOURS
        .iter()
        .find(|(name, _)| *name == state)
        .map_or("", |(_, hex)| hex)
}

/// "architecture a1b2c3d"; a failed fetch says so, and which commit it reads when it has one.
fn source_words(repo: &Source) -> String {
    let (name, sha) = (plain(&repo.name), &repo.sha[..repo.sha.len().min(7)]);
    match &repo.error {
        Some(error) if sha.is_empty() => format!("{name} not fetched ({})", plain(error)),
        Some(error) => format!("{name} not fetched ({}), reads {sha}", plain(error)),
        None if sha.is_empty() => format!("{name} not fetched"),
        None => format!("{name} {sha}"),
    }
}

fn indented(words: &str) -> String {
    format!("$`\\phantom{{{BAR}}}`$ {words}")
}

fn ticket_lines(repos: &[Source]) -> [String; 2] {
    let second = if repos.is_empty() {
        NO_REPOS.to_string()
    } else {
        let named: Vec<String> = repos.iter().map(source_words).collect();
        format!(
            "Reference repos at their latest main · {}.",
            named.join(" · ")
        )
    };
    [indented(READS), indented(&second)]
}

/// The rows of the six steps. `states[i]` is step i+1's (state, why): done, now, waits, next or skipped.
pub(crate) fn rows(states: &[(&str, Option<&str>)], repos: &[Source]) -> String {
    let mut lines = Vec::new();
    for (at, (state, why)) in states.iter().enumerate() {
        let name = STEPS[at];
        let bar = format!("$`\\color{{{}}}{{{BAR}}}`$", colour(state));
        let line = match (*state, why) {
            ("skipped", Some(why)) => format!("{bar} {name} · skipped ({}).", plain(why)),
            ("skipped", None) => format!("{bar} {name} · skipped."),
            ("now" | "waits", _) => format!("{bar} **{name}** · {}", HOW[at]),
            _ => format!("{bar} {name} · {}", HOW[at]),
        };
        lines.push(line);
        if at + 1 == TICKET && ["done", "now", "waits"].contains(state) {
            lines.extend(ticket_lines(repos));
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(state: &'static str) -> Vec<(&'static str, Option<&'static str>)> {
        vec![(state, None); STEPS.len()]
    }

    fn source(name: &str, sha: &str, error: Option<&str>) -> Source {
        Source {
            name: name.into(),
            sha: sha.into(),
            error: error.map(str::to_string),
        }
    }

    fn bar(hex: &str) -> String {
        format!("$`\\color{{{hex}}}{{\\rule{{32px}}{{6px}}}}`$")
    }

    #[test]
    fn a_row_says_each_state() {
        let mut states = all("next");
        states[0] = ("done", None);
        states[1] = ("skipped", Some("no ticket"));
        states[2] = ("now", None);
        states[3] = ("waits", None);
        let said = rows(&states, &[]);
        let lines: Vec<&str> = said.lines().collect();
        let row = |name: &str| *lines.iter().find(|l| l.contains(name)).unwrap();
        assert!(row("Lock").starts_with(&format!("{} Lock · holds", bar("#2da44e"))));
        assert_eq!(
            row("Ticket ·"),
            format!("{} Ticket · skipped (no ticket).", bar("#8c959f"))
        );
        assert!(row("Code").starts_with(&format!("{} **Code** · reads", bar("#0969da"))));
        assert!(row("Find").starts_with(&format!("{} **Find** · answers", bar("#bf8700"))));
        assert!(row("Comments").starts_with(&format!("{} Comments · posts", bar("#8c959f"))));
        assert!(
            row("Verdict").ends_with(
                "Verdict · gives its verdict, says what it did not check, and takes the lock off."
            ),
            "{said}"
        );
    }

    #[test]
    fn a_skipped_step_with_no_reason_still_says_skipped() {
        let mut states = all("next");
        states[4] = ("skipped", None);
        assert!(rows(&states, &[]).contains("Comments · skipped."));
    }

    #[test]
    fn ticket_lines_show_only_when_ticket_ran() {
        let repos = [
            source("architecture", &format!("a1b2c3d{}", "0".repeat(33)), None),
            source(
                "platform library",
                &format!("4e5f6a7{}", "0".repeat(33)),
                None,
            ),
        ];
        let mut states = all("next");
        states[1] = ("done", None);
        let said = rows(&states, &repos);
        assert!(said.contains(&format!("{} {READS}", "$`\\phantom{\\rule{32px}{6px}}`$")));
        assert!(said.contains(
            "Reference repos at their latest main · architecture a1b2c3d · platform library 4e5f6a7."
        ));
        for state in ["next", "skipped"] {
            states[1] = (state, None);
            let said = rows(&states, &repos);
            assert!(!said.contains("Reads decision records"), "{state}: {said}");
            assert!(!said.contains("Reference repos"), "{state}: {said}");
        }
        for state in ["now", "waits"] {
            states[1] = (state, None);
            assert!(rows(&states, &repos).contains("Reads decision records"));
        }
        let failed = [
            source(
                "architecture",
                &format!("a1b2c3d{}", "0".repeat(33)),
                Some("no access to origin"),
            ),
            source("platform library", "", Some("x")),
            source("tools", "", None),
        ];
        states[1] = ("done", None);
        let said = rows(&states, &failed);
        assert!(said.contains("architecture not fetched (no access to origin), reads a1b2c3d"));
        assert!(said.contains("platform library not fetched (x) · tools not fetched."));
        assert!(rows(&states, &[]).contains("No reference repos set"));
    }
}

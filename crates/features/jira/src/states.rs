//! The State column of a status comment, filled by prw from GitHub and never typed by a session: each row of a table
//! with a "Pull request" and a "State" column has its PR read again at every post or update of the comment, "Open",
//! "Merged (`<merge sha>`)" or "Closed"; "Unknown" when GitHub does not answer.
use prw_core::github::{Github, PrState};
use prw_core::settings::Repo;

const OPEN: &str = "Open";
const MERGED: &str = "Merged";
const CLOSED: &str = "Closed";
const UNKNOWN: &str = "Unknown";

/// "Merged (`1a2b3c4`)": the merge commit, seven characters.
fn merged(oid: &str) -> String {
    format!("{MERGED} (`{}`)", oid.chars().take(7).collect::<String>())
}

/// (repo, number) of the PR a cell links: `https://<host>/<owner>/<repo>/pull/<number>`.
fn pull_of(cell: &str) -> Option<(Repo, u64)> {
    let at = cell.find("/pull/")?;
    let start = cell[..at].rfind("://")? + 3;
    let mut path = cell[start..at].split('/');
    let (host, owner, repo) = (path.next()?, path.next()?, path.next()?);
    let number: String = cell[at + 6..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let number = number.parse().ok()?;
    path.next()
        .is_none()
        .then(|| (Repo::at(host, &format!("{owner}/{repo}")), number))
}

/// The State cell's words for a PR's state.
fn words(state: &PrState) -> String {
    match state {
        PrState::Open => OPEN.into(),
        PrState::Merged { sha } if sha.is_empty() => MERGED.into(),
        PrState::Merged { sha } => merged(sha),
        PrState::Closed => CLOSED.into(),
        PrState::Unknown => UNKNOWN.into(),
    }
}

fn cells(line: &str) -> Vec<String> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(|cell| cell.trim().to_string())
        .collect()
}

fn column(header: &[String], name: &str) -> Option<usize> {
    header
        .iter()
        .position(|cell| cell.to_lowercase().contains(name))
}

/// The comment's markdown with each table's State column read from GitHub.
pub fn fill(markdown: &str) -> String {
    let lines: Vec<&str> = markdown.split('\n').collect();
    let mut github = None;
    let mut out: Vec<String> = Vec::new();
    let (mut at, mut fenced) = (0, false);
    while at < lines.len() {
        let line = lines[at];
        if line.starts_with("```") {
            fenced = !fenced;
        }
        let header = (!fenced && line.starts_with('|')).then(|| cells(line));
        let columns = header
            .as_ref()
            .and_then(|head| Some((column(head, "pull request")?, column(head, "state")?)));
        let Some((pulls, state)) = columns else {
            out.push(line.to_string());
            at += 1;
            continue;
        };
        out.push(line.to_string());
        at += 1;
        while at < lines.len() && lines[at].starts_with('|') {
            let mut row = cells(lines[at]);
            let rule = row
                .iter()
                .all(|cell| !cell.is_empty() && cell.chars().all(|c| ":-".contains(c)));
            let pull = row.get(pulls).and_then(|cell| pull_of(cell));
            if let (false, Some((repo, number))) = (rule, pull) {
                row.resize(row.len().max(state + 1), String::new());
                row[state] = match github.get_or_insert_with(Github::find) {
                    Ok(github) => words(&github.pr(&repo, number).state()),
                    Err(_) => UNKNOWN.into(),
                };
                out.push(format!("| {} |", row.join(" | ")));
            } else {
                out.push(lines[at].to_string());
            }
            at += 1;
        }
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A text the check flags is a failure; a sentence over 25 words or an AI tell is one.
    fn passes(name: &str, text: &str) {
        let (lines, flagged) = prw_writing::report(name, text);
        assert!(
            !flagged,
            "{name} fails the writing check:\n{}",
            lines.join("\n")
        );
    }

    #[test]
    fn every_word_prw_writes_in_jira_passes_the_writing_check() {
        passes("the For QA heading", crate::qa::HEADING);
        for (name, text) in [("open", OPEN), ("closed", CLOSED), ("unknown", UNKNOWN)] {
            passes(name, text);
        }
        passes("merged", &merged("1a2b3c4d5e6f"));
        assert_eq!(merged("1a2b3c4d5e6f"), "Merged (`1a2b3c4`)");
        passes("merged with no commit", MERGED);
    }
}

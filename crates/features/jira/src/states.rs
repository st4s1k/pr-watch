//! The State column of a status comment, filled by prw from GitHub and never typed by a session: each row of a table
//! with a "Pull request" and a "State" column has its PR read again at every post or update of the comment, "Open",
//! "Merged (`<merge sha>`)" or "Closed"; "Unknown" when GitHub does not answer.
use std::time::Duration;

use prw_core::gh::Gh;
use serde_json::Value;

const LIMIT: Duration = Duration::from_secs(30);
const OPEN: &str = "Open";
const MERGED: &str = "Merged";
const CLOSED: &str = "Closed";
const UNKNOWN: &str = "Unknown";

/// "Merged (`1a2b3c4`)": the merge commit, seven characters.
fn merged(oid: &str) -> String {
    format!("{MERGED} (`{}`)", oid.chars().take(7).collect::<String>())
}

/// (host, owner/repo, number) of the PR a cell links: `https://<host>/<owner>/<repo>/pull/<number>`.
fn pull_of(cell: &str) -> Option<(String, String, String)> {
    let at = cell.find("/pull/")?;
    let start = cell[..at].rfind("://")? + 3;
    let mut path = cell[start..at].split('/');
    let (host, owner, repo) = (path.next()?, path.next()?, path.next()?);
    let number: String = cell[at + 6..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    (!number.is_empty() && path.next().is_none())
        .then(|| (host.into(), format!("{owner}/{repo}"), number))
}

fn state_of(gh: &Gh, (host, repo, number): &(String, String, String)) -> String {
    let args: Vec<String> = [
        "pr",
        "view",
        number,
        "--repo",
        repo,
        "--json",
        "state,mergeCommit",
    ]
    .iter()
    .map(|arg| arg.to_string())
    .collect();
    let Ok(reply) = gh.call(host, &args, LIMIT) else {
        return UNKNOWN.into();
    };
    let Ok(pr) = serde_json::from_str::<Value>(&reply.out) else {
        return UNKNOWN.into();
    };
    match pr["state"].as_str() {
        Some("OPEN") => OPEN.into(),
        Some("MERGED") => match pr["mergeCommit"]["oid"].as_str() {
            Some(oid) => merged(oid),
            None => MERGED.into(),
        },
        Some("CLOSED") => CLOSED.into(),
        _ => UNKNOWN.into(),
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
#[allow(clippy::disallowed_methods)] // stray until github-owner
pub fn fill(markdown: &str) -> String {
    let lines: Vec<&str> = markdown.split('\n').collect();
    let mut gh = None;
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
            if let (false, Some(pull)) = (rule, pull) {
                if gh.is_none() {
                    gh = Some(Gh::find());
                }
                row.resize(row.len().max(state + 1), String::new());
                row[state] = match gh.as_ref() {
                    Some(Ok(gh)) => state_of(gh, &pull),
                    _ => UNKNOWN.into(),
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

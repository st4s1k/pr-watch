// The Build row's times of the item handed to its check: its build session's READY line and the start before it, both in its
// own lane's lines. Its own READY names its commit; else it is the last READY before its check whose commit has the same
// subject (the runner moves the commit onto main before the check; a fix session's commit keeps the build's subject). None
// (an item shipped by hand, its session cut off): no times, never an older build's (the maintainer's card, 2026-10-15:
// "Build 216 min · 03:19 – 06:55", the times of a build from the night before). It was devboard/hooks/reader/buildspan.ts.
use super::donegit::git;
use super::lanes::{stamp_at, start_item};
use jiff::Timestamp;
use std::path::Path;

const READY: &str = "build session: READY ";

/// The item its start line names and the times of its start and its READY
pub struct Span {
    pub item: Option<String>,
    pub from: Option<Timestamp>,
    pub to: Option<Timestamp>,
}

/// The index of the last line before `end` that `test` likes, none for no such line
fn last_index(lines: &[String], end: usize, test: impl Fn(&String) -> bool) -> Option<usize> {
    lines[..end.min(lines.len())].iter().rposition(test)
}

/// The span of the commit `sha` checked at line `at`; `title`: its title, from its subject
pub fn span(repo: &Path, lines: &[String], sha: &str, at: usize, title: &str) -> Span {
    let ready = own_ready(repo, lines, sha, at, title);
    let began = ready.and_then(|r| last_index(lines, r, |l| l.contains(" start: ")));
    Span {
        item: began.map(|i| start_item(&lines[i])),
        from: began.and_then(|i| stamp_at(&lines[i])),
        to: ready.and_then(|i| stamp_at(&lines[i])),
    }
}

/// The line of its own READY
fn own_ready(repo: &Path, lines: &[String], sha: &str, at: usize, title: &str) -> Option<usize> {
    let own = last_index(lines, lines.len(), |l| l.contains(&format!("{READY}{sha}")));
    if own.is_some() || title.is_empty() {
        return own;
    }
    let last = last_index(lines, at + 1, |l| l.contains(READY))?;
    let commit = lines[last]
        .split_once(READY)
        .map_or("", |(_, rest)| rest)
        .split(' ')
        .next()
        .unwrap_or("");
    // a commit git no longer has names no build: the card then shows no times, as for an item shipped by hand
    let subject = git(
        repo,
        &["log", "-1", "--format=%s", commit],
        "git log of the built commit",
    )
    .unwrap_or_default();
    (super::shipping::title(&subject) == title).then_some(last)
}

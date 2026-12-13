use super::donegit::subject_of;
use super::lanes::{is_start, stamp_at, start_item};
use super::Kept;
use jiff::Timestamp;
use std::path::Path;

const READY: &str = "build session: READY ";

pub struct Span {
    pub item: Option<String>,
    pub from: Option<Timestamp>,
    pub to: Option<Timestamp>,
}

fn last_index(lines: &[String], end: usize, test: impl Fn(&String) -> bool) -> Option<usize> {
    lines[..end.min(lines.len())].iter().rposition(test)
}

pub fn span(
    kept: &mut Kept,
    repo: &Path,
    lines: &[String],
    sha: &str,
    at: usize,
    title: &str,
) -> Span {
    let ready = own_ready(kept, repo, lines, sha, at, title);
    let began = ready
        .and_then(|r| last_index(lines, r, |l| is_start(l)))
        .or_else(|| {
            last_index(lines, at.saturating_add(1), |l| {
                is_start(l)
                    && ((!sha.is_empty() && l.contains(sha))
                        || (!title.is_empty()
                            && super::queue::matches_in_flight(title, &start_item(l))))
            })
        });
    Span {
        item: began.map(|i| start_item(&lines[i])),
        from: began.and_then(|i| stamp_at(&lines[i])),
        to: ready.and_then(|i| stamp_at(&lines[i])),
    }
}

fn own_ready(
    kept: &mut Kept,
    repo: &Path,
    lines: &[String],
    sha: &str,
    at: usize,
    title: &str,
) -> Option<usize> {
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
    let subject = subject_of(kept, repo, commit, "git log of the built commit").unwrap_or_default();
    (super::shipping::title(&subject) == title).then_some(last)
}

#[cfg(test)]
#[path = "tests/buildspan.rs"]
mod tests;

// What the devboard tells after it updated (the maintainer, 2026-11-05: "would be nice to se what's chaged somewhere"). At
// start the window reads the last commit it showed from state/.board-built, and lists the titles of the program commits
// between them (the window files stamp.rs counts) as one note in Notifications. Commits with one title are one line: "T
// (parts 2 to 4 of 5)" when their bodies say "Part N of M.", else "T ×2". A commit title is the queue item's title.
// The file is the restart record, one JSON line per start on new code ({"sha","at","titles"}, oldest first, the last 50
// kept): its last line is the commit shown last, and the Released card's Devboard rows are its lines (reader/boards.rs).
// A line that is no JSON is the old bare sha. No file before is no note, as the app's first install has no What's new.
use crate::cmds::devhome::DevHome;
use crate::reader::parts::part_said;
use crate::stamp::Stamp;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;
use std::sync::LazyLock;

/// The restart record, in the tools folder's state
const FILE: &str = "state/.board-built";
/// How many starts the record keeps
const KEPT: usize = 50;

/// "Parts 3 and 4 of 5." or "Part 2 of 5." at the start of a commit's body
pub(crate) static PARTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^Parts? (\d+)(?: (?:and|to) (\d+))? of (\d+)\.").expect("a fixed pattern")
});

/// The note's key (it is marked seen by it) and the lines, newest first
pub struct News {
    pub key: String,
    pub titles: Vec<String>,
}

/// One start of the window on new code: the commit it ran, when, and the lines it told
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Start {
    pub sha: String,
    #[serde(default)]
    pub at: Option<i64>,
    #[serde(default)]
    pub titles: Vec<String>,
}

/// The starts kept, oldest first; none when there is no file
pub fn starts(tools: &Path) -> Vec<Start> {
    let text = std::fs::read_to_string(DevHome::of(&tools).join(FILE)).unwrap_or_default();
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| {
            serde_json::from_str(l).unwrap_or_else(|_| Start {
                sha: l.to_string(),
                at: None,
                titles: vec![],
            })
        })
        .collect()
}

/// The lines for commits (subject, body), newest first: those with one title are one line, at the newest one's place
fn join(commits: &[(&str, &str)]) -> Vec<String> {
    let mut lines: Vec<String> = vec![];
    let mut done: Vec<String> = vec![];
    let head = |t: &str| part_said(t).map_or_else(|| t.to_string(), |(head, _, _)| head); // a part's commit joins its item's others
    for (subject, _) in commits {
        let title = head(subject);
        if done.contains(&title) {
            continue;
        }
        done.push(title.clone());
        let same: Vec<(&str, &str)> = commits
            .iter()
            .filter(|(t, _)| head(t) == title)
            .copied()
            .collect();
        let parts: Vec<_> = same
            .iter()
            .filter_map(|(_, b)| PARTS.captures(b.trim_start()))
            .collect();
        let num =
            |c: &regex::Captures, i: usize| c.get(i).and_then(|m| m.as_str().parse::<u32>().ok());
        lines.push(match same.len() {
            1 => subject.to_string(),
            n if parts.len() == n => {
                let lo = parts.iter().filter_map(|c| num(c, 1)).min().unwrap_or(0);
                let hi = parts
                    .iter()
                    .filter_map(|c| num(c, 2).or(num(c, 1)))
                    .max()
                    .unwrap_or(lo);
                let of = num(&parts[0], 3).unwrap_or(0);
                if lo == hi {
                    format!("{title} (part {lo} of {of})")
                } else {
                    format!("{title} (parts {lo} to {hi} of {of})")
                }
            }
            n => format!("{title} ×{n}"),
        });
    }
    lines
}

/// The lines of the program commits `before..built`, newest first; none when git cannot say
fn titles(tools: &Path, before: &str, built: &str) -> Vec<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(tools.join("board-window"))
        .args([
            "log",
            "--format=%x00%s%n%b",
            &format!("{before}..{built}"),
            "--",
        ])
        .args(Stamp::window_from())
        .output()
        .ok()
        .filter(|o| o.status.success());
    let Some(out) = out else { return vec![] };
    let text = String::from_utf8_lossy(&out.stdout);
    let commits: Vec<(&str, &str)> = text
        .split('\0')
        .skip(1)
        .map(|c| c.split_once('\n').unwrap_or((c, "")))
        .map(|(subject, body)| (subject.trim(), body))
        .filter(|(subject, _)| !subject.is_empty())
        .collect();
    join(&commits)
}

/// The program commits since the commit kept before, once; the record then holds a start for `built`. None while no commit
/// is kept, it is the same or git cannot say
pub fn read(tools: &Path, built: Option<&str>) -> Option<News> {
    let built = built?;
    let mut all = starts(tools);
    let before = all.last().map(|s| s.sha.clone());
    if before.as_deref() == Some(built) {
        return None;
    }
    let titles = before
        .as_deref()
        .map(|b| titles(tools, b, built))
        .unwrap_or_default();
    all.push(Start {
        sha: built.to_string(),
        at: Some(jiff::Timestamp::now().as_second()),
        titles: titles.clone(),
    });
    let from = all.len().saturating_sub(KEPT);
    let text: String = all[from..]
        .iter()
        .filter_map(|s| serde_json::to_string(s).ok())
        .map(|l| l + "\n")
        .collect();
    let _ = std::fs::create_dir_all(DevHome::of(&tools).join("state"));
    let _ = std::fs::write(DevHome::of(&tools).join(FILE), text);
    before?;
    (!titles.is_empty()).then(|| News {
        key: format!("built:{built}"),
        titles,
    })
}

/// The note's first line
pub fn head(n: usize) -> String {
    format!(
        "Devboard updated: {n} {}",
        if n == 1 { "change" } else { "changes" }
    )
}

#[cfg(test)]
#[path = "tests/whatsnew.rs"]
mod tests;

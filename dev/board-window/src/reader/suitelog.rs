// The tests job's suite log of a release, for the Log button under the Tests card (the read in Rust, part 9; the window no longer
// runs `progress --suite`). What failed first: each failed test (its class and name, the last frame of its traceback and the
// first lines of its error) and each check of tests/run.sh that failed, from the rerun when it ran tests and failed too, else
// from the full run. Then the whole log: the full run's, then the rerun's, its last 4000 lines (the cut ones counted). The log is
// sessions/suite-<sha7>.log of the release's commit (`git rev-list -n1 <tag>`) and its .rerun. It was suitelog.ts and the
// failures and checks of failedtests.ts in devboard/hooks/reader/. A log that is gone says so, with its path.
use super::donegit::git;
use super::sessions::work_of;
use crate::cmds::devhome::DevHome;
use crate::Error;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// The whole log, from its end: a full run is about 2,600 lines
const LINES: usize = 4000;
/// Lines a failure shows
const SHOWN: usize = 6;
/// Places a check names, at most
const PLACES: usize = 6;
const NOT_THE_ERROR: [&str; 3] = ["Traceback", "During handling", "The above exception"];

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

static HEAD: LazyLock<Regex> = LazyLock::new(|| re(r"^(FAIL|ERROR): (\S+) \(([\p{L}\p{N}_.]+)\)"));
static SEP: LazyLock<Regex> = LazyLock::new(|| re(r"^(-{20,}|={20,})$"));
static SECTION: LazyLock<Regex> = LazyLock::new(|| re(r"^== (.+)$"));
static PLACE: LazyLock<Regex> = LazyLock::new(|| re(r"^([\p{L}\p{N}_./-]+:\d+):"));
static RAN: LazyLock<Regex> = LazyLock::new(|| re(r"^Ran [1-9]\d* tests?"));

/// A test or a check that failed: its name and the lines that say why
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Failure {
    pub name: String,
    pub lines: Vec<String>,
}

/// A release's suite log: what failed first, then the log's last lines and how many earlier ones are not shown
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SuiteLog {
    pub tag: String,
    pub failed: Vec<Failure>,
    pub log: Vec<String>,
    pub cut: usize,
}

/// A line that is the error itself: at the left, no traceback head
pub(crate) fn is_error(line: &str) -> bool {
    !line.trim().is_empty()
        && !line.starts_with(char::is_whitespace)
        && !NOT_THE_ERROR.iter().any(|n| line.starts_with(n))
}

/// Each failed test once, in the log's order, with the last frame of its traceback and the error's first lines; `root` is the
/// test checkout's path, which is cut out of the lines
pub(crate) fn failures(lines: &[&str], root: &str) -> Vec<Failure> {
    let (mut found, mut seen, mut i) = (vec![], HashSet::new(), 0);
    while i < lines.len() {
        let Some(m) = HEAD.captures(lines[i]) else {
            i += 1;
            continue;
        };
        let name = format!("{}.{}", m[3].replacen("tests.", "", 1), &m[2]);
        let mut j = i + 1; // its docstring and the dashes
        while j < lines.len() && !lines[j].starts_with("Traceback") && !HEAD.is_match(lines[j]) {
            j += 1;
        }
        let mut k = j + 1;
        let mut block = vec![];
        while k < lines.len() && !SEP.is_match(lines[k]) && !HEAD.is_match(lines[k]) {
            block.push(lines[k]);
            k += 1;
        }
        let shown = match block.iter().position(|l| is_error(l)) {
            Some(at) => &block[at.saturating_sub(2)..],
            None => &block[block.len().saturating_sub(3)..],
        };
        if seen.insert(name.clone()) {
            let said = shown
                .iter()
                .filter(|l| !l.trim().is_empty())
                .map(|l| l.trim_end().replace(root, ""))
                .take(SHOWN)
                .collect();
            found.push(Failure { name, lines: said });
        }
        i = k;
    }
    found
}

/// Each section of tests/run.sh whose own FAIL line says it failed (a test's "FAIL: " head is not one): its name, what it said and
/// the places its section names, up to 6, those after the FAIL line too
fn checks(lines: &[&str]) -> Vec<Failure> {
    let mut places: Vec<Vec<String>> = vec![]; // the places each section names
    let mut found: Vec<(String, String, usize)> = vec![]; // a failed check: its name, its words and its section
    let mut section: Option<(String, usize)> = None;
    for line in lines {
        if let Some(h) = SECTION.captures(line) {
            places.push(vec![]);
            section = Some((h[1].trim().to_string(), places.len() - 1));
            continue;
        }
        let Some((name, at)) = &section else { continue };
        if let Some(p) = PLACE.captures(line).filter(|_| places[*at].len() < PLACES) {
            places[*at].push(p[1].to_string());
        }
        let failed = line
            .strip_prefix("FAIL ")
            .filter(|w| !w.is_empty() && !w.starts_with(':'));
        if let (Some(words), true) = (failed, name != "tests") {
            let slug: String = name
                .to_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect();
            let slug = slug
                .split('-')
                .filter(|p| !p.is_empty())
                .collect::<Vec<_>>()
                .join("-");
            found.push((format!("check.{slug}"), words.to_string(), *at));
        }
    }
    found
        .into_iter()
        .map(|(name, words, at)| Failure {
            name,
            lines: std::iter::once(words).chain(places[at].clone()).collect(),
        })
        .collect()
}

/// The test checkout's path with the slash after it, which the log names its files by
fn root_of(tools: &Path) -> String {
    format!("{}/", work_of(tools).join("test").display())
}

/// The suite log of the release `tag` (or `main <sha7>`): what failed first, then the log's last lines. Why not, when it cannot be read: git cannot
/// find the tag, or the log is gone
pub fn read(tools: &Path, tag: &str) -> Result<SuiteLog, Error> {
    let sha = match tag.strip_prefix("main ") {
        Some(short) => short.to_string(), // a release cut's suite: the tag is its sha7
        None => git(
            &tools.join(".."),
            &["rev-list", "-n1", tag],
            &format!("git rev-list of {tag}"),
        )?
        .trim()
        .to_string(),
    };
    let sha = sha.as_str();
    if sha.is_empty() {
        return Err(Error::Unread(format!("No suite log for {tag}.")));
    }
    let path = DevHome::of(&tools)
        .join("sessions")
        .join(format!("suite-{}.log", &sha[..sha.len().min(7)]));
    let shown = format!(
        "sessions/{}",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("")
    );
    let text = |p: &Path| std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned());
    let full = match text(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Err(Error::Unread(format!(
                "No suite log for {tag}: {shown} is gone."
            )))
        }
        Err(e) => {
            return Err(Error::IoAt {
                at: shown,
                source: e,
            })
        }
    };
    let rerun = text(&PathBuf::from(format!("{}.rerun", path.display()))).ok();
    let (full, rerun): (Vec<&str>, Option<Vec<&str>>) = (
        full.lines().collect(),
        rerun.as_deref().map(|t| t.lines().collect()),
    );
    // the rerun failed too: it ran tests and did not pass them all
    let ran = rerun.as_ref().is_some_and(|r| {
        r.iter().any(|l| RAN.is_match(l)) && !r.iter().any(|l| l.starts_with("ALL CHECKS PASSED"))
    });
    let mut whole: Vec<String> = full.iter().map(|l| l.to_string()).collect();
    if let Some(r) = rerun.as_ref().filter(|r| !r.is_empty()) {
        whole.extend([
            "".to_string(),
            format!("── the rerun of the failed tests {}", "─".repeat(40)),
        ]);
        whole.extend(r.iter().map(|l| l.to_string()));
    }
    let from = if ran {
        rerun.as_deref().unwrap_or(&[])
    } else {
        &full[..]
    };
    let root = root_of(tools);
    let failed = failures(from, &root)
        .into_iter()
        .chain(checks(from))
        .collect();
    let cut = whole.len().saturating_sub(LINES);
    Ok(SuiteLog {
        tag: tag.into(),
        failed,
        log: whole.split_off(cut),
        cut,
    })
}

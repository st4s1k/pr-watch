// A check's log for the Check log part under In flight: the steps that have a log, the step shown (the last that has one, the one
// the check stopped at, unless you pick), what failed first and the log's last lines. The Tools lane's check has one log; the
// other lanes' have one per step. Read on a thread of its own by the window (checklog.rs there), never in a frame.
use super::stagelog::{Opens, QUEUE};
use super::suitelog::{failures, Failure};
use crate::cmds::devhome::DevHome;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::LazyLock;

/// Lines shown, from the log's end
const LAST: usize = 30;
/// Lines a failure shows
const SHOWN: usize = 6;

/// A nextest line that names a failed test: "FAIL [ 0.2s] ( 1/2) prw tests::the_x"
static FAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^ *(?:FAIL|TIMEOUT|SIGTERM|SIGKILL|SIGSEGV|SIGABRT|ABORT|EXEC-FAIL|XFAIL) +\[[^\]]*\] +(?:\( *\d+/\d+\) +)?(\S+) (\S+)").expect("a fixed pattern")
});

/// One check log: its steps, the one shown, what failed, its last lines and how many earlier ones are not shown
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CheckLog {
    pub steps: Vec<String>,
    pub step: String,
    pub failed: Vec<Failure>,
    pub log: Vec<String>,
    pub cut: usize,
}

/// Each failed test nextest names, once, with the lines from its "panicked at" (up to 6) before the next failed one
fn nextest(lines: &[&str]) -> Vec<Failure> {
    let mut found: Vec<Failure> = vec![];
    for (n, line) in lines.iter().enumerate() {
        let Some(m) = FAIL.captures(line) else {
            continue;
        };
        let name = format!("{}::{}", &m[1], &m[2]);
        let end = lines[n + 1..]
            .iter()
            .position(|l| FAIL.is_match(l))
            .map_or(lines.len(), |i| n + 1 + i);
        let at = lines[n + 1..end]
            .iter()
            .position(|l| l.contains("panicked at "));
        let said = at.map_or(vec![], |i| {
            lines[n + 1 + i..end]
                .iter()
                .filter(|l| !l.trim().is_empty())
                .map(|l| l.trim_end().to_string())
                .take(SHOWN)
                .collect()
        });
        match found.iter_mut().find(|f| f.name == name) {
            Some(old) if old.lines.is_empty() => old.lines = said,
            Some(_) => {}
            None => found.push(Failure { name, lines: said }),
        }
    }
    found
}

/// The log of the step `pick` (else the last that has a file), the paths under `tools`; none when no file exists (the part says
/// "log removed")
pub fn read(tools: &Path, opens: &Opens, pick: Option<&str>) -> Option<CheckLog> {
    let have: Vec<(&String, String)> = opens
        .logs
        .iter()
        .filter_map(|(step, path)| {
            let text =
                String::from_utf8_lossy(&std::fs::read(DevHome::of(&tools).join(path)).ok()?)
                    .into_owned();
            Some((
                step,
                if path == QUEUE {
                    opens.keep.lines(&text).join("\n")
                } else {
                    text
                },
            ))
        })
        .collect();
    let (step, text) = have
        .iter()
        .find(|(s, _)| Some(s.as_str()) == pick)
        .or(have.last())?;
    let lines: Vec<&str> = text.lines().collect();
    let mut failed = nextest(&lines);
    failed.extend(failures(&lines, ""));
    let from = lines.len().saturating_sub(LAST);
    Some(CheckLog {
        steps: have.iter().map(|(s, _)| s.to_string()).collect(),
        step: step.to_string(),
        failed,
        log: lines[from..].iter().map(|l| l.to_string()).collect(),
        cut: from,
    })
}

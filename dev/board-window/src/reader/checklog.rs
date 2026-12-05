use super::stagelog::{Opens, QUEUE};
use super::suitelog::{failures, Failure};
use crate::cmds::devhome::DevHome;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::LazyLock;

const LAST: usize = 30;
const SHOWN: usize = 6;

static FAIL: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(
        r"^ *(?:FAIL|TIMEOUT|SIGTERM|SIGKILL|SIGSEGV|SIGABRT|ABORT|EXEC-FAIL|XFAIL) +\[[^\]]*\] +(?:\( *\d+/\d+\) +)?(\S+) (\S+)"
    )
});

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CheckLog {
    pub steps: Vec<String>,
    pub step: String,
    pub failed: Vec<Failure>,
    pub log: Vec<String>,
    pub cut: usize,
}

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

pub fn read(tools: &Path, opens: &Opens, pick: Option<&str>) -> Option<CheckLog> {
    let have: Vec<(&String, String)> = opens
        .logs
        .iter()
        .filter_map(|(step, path)| {
            let text = String::from_utf8_lossy(&std::fs::read(DevHome::of(tools).join(path)).ok()?)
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
        steps: have.iter().map(|(s, _)| (*s).clone()).collect(),
        step: (*step).clone(),
        failed,
        log: lines[from..]
            .iter()
            .map(std::string::ToString::to_string)
            .collect(),
        cut: from,
    })
}

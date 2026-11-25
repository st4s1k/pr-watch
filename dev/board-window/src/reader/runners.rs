// What a runner's block takes from the process table (part 3 of the item): a release being cut, a test rerun, a planned
// restart. It was devboard/hooks/reader/building.ts's releasing, rerunning and planned.
use super::procs::Proc;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, SystemTime};

/// A release being cut: its version, and how long it has run
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Releasing {
    pub version: String,
    pub minutes: u64,
    pub seconds: u64,
}

/// bin/release.sh cutting a release now: one of `tree`'s runner (`bugs`), or one of no runner's but the feature runner's,
/// not under `not` (the other runners' trees)
pub fn releasing(
    table: &[Proc],
    tree: &HashSet<String>,
    bugs: bool,
    not: &HashSet<String>,
) -> Option<Releasing> {
    let found = table.iter().find(|p| {
        tree.contains(&p.pid) == bugs
            && !not.contains(&p.pid)
            && release_version(&p.command).is_some()
    })?;
    let version = release_version(&found.command)?.to_string();
    Some(Releasing {
        version,
        minutes: found.secs / 60,
        seconds: found.secs,
    })
}

/// The version after `bin/release.sh` in a command ("v" and a digit), else none
fn release_version(command: &str) -> Option<&str> {
    let (_, tail) = command.split_once("bin/release.sh ")?;
    let word = tail.split_whitespace().next()?;
    let digit = word.strip_prefix('v')?.chars().next()?.is_ascii_digit();
    digit.then_some(word)
}

/// A test rerun: what it runs (a class, or "N tests" by name) and how long it has run
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Rerun {
    pub what: String,
    pub minutes: u64,
}

/// A test rerun: a class, or the failed tests by name (`tests/run.sh test_a test_b`)
pub fn rerunning(table: &[Proc]) -> Option<Rerun> {
    let (p, names) = table
        .iter()
        .find_map(|p| Some((p, rerun_names(&p.command)?)))?;
    let by_name = names.iter().all(|n| n.matches('.').count() == 2);
    let what = if by_name {
        format!("{} tests", names.len())
    } else {
        names.join(" ")
    };
    Some(Rerun {
        what,
        minutes: p.secs / 60,
    })
}

/// The test names at the end of a command: `tests/run.sh` and one or more `test_x.y` words, nothing after
fn rerun_names(command: &str) -> Option<Vec<&str>> {
    let (_, tail) = command.rsplit_once("tests/run.sh ")?;
    let names: Vec<&str> = tail.split_whitespace().collect();
    let word = |n: &&str| {
        n.strip_prefix("test_").is_some_and(|r| {
            !r.is_empty()
                && r.chars()
                    .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
        })
    };
    (!names.is_empty() && names.iter().all(word)).then_some(names)
}

/// That runner is in a planned restart (prw-dev run restart: its mark .restart-<tmux session>, younger than 3 h)
pub fn planned(state: &Path, session: &str, now: SystemTime) -> bool {
    let Ok(mark) =
        std::fs::metadata(state.join(format!(".restart-{session}"))).and_then(|m| m.modified())
    else {
        return false;
    };
    now.duration_since(mark)
        .is_ok_and(|age| age < Duration::from_secs(3 * 3600))
}

/// An item's own full suite: `tests/run.sh` with no test named (the runner before 2026-10-06 checked with it)
pub fn own_suite(table: &[Proc]) -> Option<&Proc> {
    table
        .iter()
        .find(|p| p.command.trim_end().ends_with("tests/run.sh"))
}

use super::procs::Proc;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::hash::BuildHasher;
use std::path::Path;
use std::time::{Duration, SystemTime};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Releasing {
    pub version: String,
    pub minutes: u64,
    pub seconds: u64,
}

pub fn releasing<S: BuildHasher, T: BuildHasher>(
    table: &[Proc],
    tree: &HashSet<String, S>,
    bugs: bool,
    not: &HashSet<String, T>,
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

fn release_version(command: &str) -> Option<&str> {
    let (_, tail) = command.split_once("bin/release.sh ")?;
    let word = tail.split_whitespace().next()?;
    let digit = word.strip_prefix('v')?.chars().next()?.is_ascii_digit();
    digit.then_some(word)
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Rerun {
    pub what: String,
    pub minutes: u64,
}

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

pub fn planned(state: &Path, session: &str, now: SystemTime) -> bool {
    let Ok(mark) =
        std::fs::metadata(state.join(format!(".restart-{session}"))).and_then(|m| m.modified())
    else {
        return false;
    };
    now.duration_since(mark)
        .is_ok_and(|age| age < Duration::from_hours(3))
}

pub fn own_suite(table: &[Proc]) -> Option<&Proc> {
    table
        .iter()
        .find(|p| p.command.trim_end().ends_with("tests/run.sh"))
}

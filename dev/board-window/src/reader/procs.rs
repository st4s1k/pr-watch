use super::shipping::ShipRun;
use super::Kept;
use crate::control::note_refusal;
use crate::error::IoAt;
use crate::Error;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::BuildHasher;
use std::process::Command;

const PS: [&str; 3] = ["-ax", "-o", "pid=,ppid=,etime=,command="];

#[derive(Clone, Debug, PartialEq)]
pub struct Proc {
    pub pid: String,
    pub ppid: String,
    pub secs: u64,
    pub command: String,
}

pub fn etime_secs(etime: &str) -> u64 {
    let (days, rest) = etime.split_once('-').unwrap_or(("", etime));
    let mut parts = [0u64; 3];
    let given: Vec<u64> = rest.split(':').map(|n| n.parse().unwrap_or(0)).collect();
    for (i, n) in given.iter().rev().take(3).enumerate() {
        parts[2 - i] = *n;
    }
    days.parse::<u64>().unwrap_or(0) * 86400 + parts[0] * 3600 + parts[1] * 60 + parts[2]
}

pub fn run_of(pid: &str) -> Option<(u64, String)> {
    let out = Command::new("/bin/ps")
        .args(["-o", "etime=,command=", "-p", pid])
        .output()
        .inspect_err(note_refusal)
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let (etime, command) = text.trim().split_once(char::is_whitespace)?;
    Some((etime_secs(etime), command.trim_start().to_string()))
}

pub fn ps_lines(text: &str) -> Vec<Proc> {
    let mut found = Vec::new();
    for line in text.lines() {
        let mut rest = line.trim_start();
        let mut word = || {
            let (w, r) = rest.split_once(char::is_whitespace)?;
            rest = r.trim_start();
            Some(w)
        };
        let (Some(pid), Some(ppid), Some(etime)) = (word(), word(), word()) else {
            continue;
        };
        let command = rest;
        found.push(Proc {
            pid: pid.into(),
            ppid: ppid.into(),
            secs: etime_secs(etime),
            command: command.into(),
        });
    }
    found
}

pub fn ps() -> Result<Vec<Proc>, Error> {
    ps_by("/bin/ps")
}

pub fn ps_by(program: &str) -> Result<Vec<Proc>, Error> {
    let out = Command::new(program)
        .args(PS)
        .output()
        .inspect_err(note_refusal)
        .at("ps")?;
    if !out.status.success() {
        let code = out
            .status
            .code()
            .map_or("a signal".to_string(), |c| c.to_string());
        let err = String::from_utf8_lossy(&out.stderr);
        let last = err
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .map_or(String::new(), |l| format!(": {}", l.trim()));
        return Err(Error::Failed(format!("ps: exit {code}{last}")));
    }
    Ok(ps_lines(&String::from_utf8_lossy(&out.stdout)))
}

pub fn panes() -> Result<Vec<(String, String)>, Error> {
    if crate::control::active_tmux() {
        return panes_by("tmux");
    }
    let table = ps()?;
    Ok(panes_from_meta(
        &crate::cmds::devhome::DevHome::mac().join("h/sessions"),
        &table,
    ))
}

pub fn panes_with(
    kept: Option<&mut Kept>,
    table: Result<&[Proc], &Error>,
) -> Result<Vec<(String, String)>, Error> {
    if crate::control::active_tmux() {
        return panes_by("tmux");
    }
    let table = table.map_err(Error::again)?;
    let dir = crate::cmds::devhome::DevHome::mac().join("h/sessions");
    Ok(match kept {
        Some(kept) => panes_from_meta_kept(kept, &dir, table),
        None => panes_from_meta(&dir, table),
    })
}

pub fn panes_from_meta(dir: &std::path::Path, table: &[Proc]) -> Vec<(String, String)> {
    panes_from_meta_with(dir, table, |p| std::fs::read_to_string(p).ok())
}

pub fn panes_from_meta_kept(
    kept: &mut Kept,
    dir: &std::path::Path,
    table: &[Proc],
) -> Vec<(String, String)> {
    panes_from_meta_with(dir, table, |p| kept.read(p))
}

fn panes_from_meta_with(
    dir: &std::path::Path,
    table: &[Proc],
    mut read: impl FnMut(&std::path::Path) -> Option<String>,
) -> Vec<(String, String)> {
    let alive: HashSet<&str> = table.iter().map(|p| p.pid.as_str()).collect();
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name();
        if !name.to_string_lossy().ends_with(".meta.json") {
            continue;
        }
        let Some(text) = read(&entry.path()) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let Some(session) = value["name"].as_str() else {
            continue;
        };
        let pid = value["pid"]
            .as_u64()
            .map(|n| n.to_string())
            .or_else(|| value["pid"].as_str().map(str::to_string));
        let Some(pid) = pid else {
            continue;
        };
        if alive.contains(pid.as_str()) {
            found.push((session.to_string(), pid));
        }
    }
    found.sort();
    found
}

pub fn panes_by(program: &str) -> Result<Vec<(String, String)>, Error> {
    let out = Command::new(program)
        .args(["list-panes", "-a", "-F", "#{session_name} #{pane_pid}"])
        .output()
        .map_err(|why| Error::Failed(format!("tmux: {why}")))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        if err.contains("no server running") {
            return Ok(Vec::new());
        }
        let code = out
            .status
            .code()
            .map_or("a signal".to_string(), |c| c.to_string());
        let last = err
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .map_or(String::new(), |l| format!(": {}", l.trim()));
        return Err(Error::Failed(format!("tmux: exit {code}{last}")));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.split_once(' '))
        .map(|(session, pid)| (session.to_string(), pid.to_string()))
        .collect())
}

pub fn trees_in(
    table: &[Proc],
    panes: &[(String, String)],
    sessions: &[&str],
) -> Vec<HashSet<String>> {
    sessions
        .iter()
        .map(|name| {
            under(
                table,
                panes
                    .iter()
                    .filter(|(session, _)| session == name)
                    .map(|(_, pid)| pid.clone())
                    .collect(),
            )
        })
        .collect()
}

pub fn holds_elsewhere<S: BuildHasher>(
    table: &[Proc],
    own: &HashSet<String, S>,
    pid: &str,
) -> bool {
    !pid.is_empty() && !own.contains(pid) && table.iter().any(|p| p.pid == pid)
}

pub fn under(table: &[Proc], roots: Vec<String>) -> HashSet<String> {
    let mut children: HashMap<&str, Vec<&str>> = HashMap::new();
    for p in table {
        children.entry(&p.ppid).or_default().push(&p.pid);
    }
    let mut found = HashSet::new();
    let mut todo = roots;
    while let Some(pid) = todo.pop() {
        if !found.insert(pid.clone()) {
            continue;
        }
        todo.extend(
            children
                .get(pid.as_str())
                .into_iter()
                .flatten()
                .map(std::string::ToString::to_string),
        );
    }
    found
}

pub fn runs(command: &str, name: &str) -> bool {
    let mut words = command.split(' ');
    let program = words.next().unwrap_or_default();
    (program == "prw-dev" || program.ends_with("/prw-dev"))
        && words.next() == Some("run")
        && words.next() == Some(name)
}

pub fn under_job(pid: &str, table: &[Proc]) -> bool {
    let parent: HashMap<&str, &Proc> = table.iter().map(|p| (p.pid.as_str(), p)).collect();
    let mut at = pid;
    for _ in 0..10 {
        let Some(up) = parent.get(at).map(|p| p.ppid.as_str()) else {
            return false;
        };
        if up == "0" || up == "1" {
            return false;
        }
        if parent.get(up).is_some_and(|p| runs(&p.command, "tests")) {
            return true;
        }
        at = up;
    }
    false
}

pub fn live_of(command: &str) -> Option<(&str, &str)> {
    let (_, tail) = command.rsplit_once("prw-dev run live ")?;
    let mut w = tail.split(' ');
    match (w.next(), w.next(), w.next()) {
        (Some(a), Some(l), None) if !a.is_empty() && !l.is_empty() => Some((a, l)),
        _ => None,
    }
}

pub fn labels(table: &[Proc]) -> HashMap<String, String> {
    let mut named = HashMap::new();
    for p in table {
        if let Some((_, label)) = live_of(&p.command) {
            named.insert(p.ppid.clone(), label.to_string());
        }
    }
    named
}

pub fn sessions_in<S: BuildHasher>(
    table: &[Proc],
    pids: &HashSet<String, S>,
) -> Vec<(String, String)> {
    let mine = table.iter().filter(|p| pids.contains(&p.pid));
    mine.filter_map(|p| live_of(&p.command))
        .map(|(answer, label)| (answer.to_string(), label.to_string()))
        .collect()
}

pub fn ship_run<S: BuildHasher>(table: &[Proc], pids: &HashSet<String, S>) -> Option<ShipRun> {
    for p in table.iter().filter(|p| pids.contains(&p.pid)) {
        let Some((_, tail)) = p.command.split_once("prw-dev run ship ") else {
            continue;
        };
        let sha: String = tail.chars().take_while(char::is_ascii_hexdigit).collect();
        if (7..=40).contains(&sha.len())
            && !tail[sha.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
        {
            return Some(ShipRun {
                sha,
                secs: p.secs,
                pid: p.pid.clone(),
            });
        }
    }
    None
}

pub fn suites_in(table: &[Proc], dir: &std::path::Path) -> Result<Vec<Proc>, Error> {
    suites_where(table, dir, false)
}

pub fn job_suites_in(table: &[Proc], dir: &std::path::Path) -> Result<Vec<Proc>, Error> {
    suites_where(table, dir, true)
}

fn suites_where(table: &[Proc], dir: &std::path::Path, of_job: bool) -> Result<Vec<Proc>, Error> {
    let mine: Vec<&Proc> = table
        .iter()
        .filter(|p| {
            p.command.contains("/bin/bash tests/run.sh") && under_job(&p.pid, table) == of_job
        })
        .collect();
    let real = dir.canonicalize();
    let Some(real) = real.ok().filter(|_| !mine.is_empty()) else {
        return Ok(vec![]);
    };
    let pids = mine
        .iter()
        .map(|p| p.pid.as_str())
        .collect::<Vec<_>>()
        .join(",");
    let out = Command::new("lsof")
        .args(["-a", "-d", "cwd", "-Fpn", "-p", &pids])
        .output()
        .at("lsof")?;
    let (mut here, mut pid) = (HashSet::new(), "");
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    for line in said.lines() {
        match (line.strip_prefix('p'), line.strip_prefix('n')) {
            (Some(p), _) => pid = p,
            (_, Some(path))
                if std::path::Path::new(path)
                    .canonicalize()
                    .is_ok_and(|c| c == real) =>
            {
                here.insert(pid.to_string());
            }
            _ => {}
        }
    }
    Ok(mine
        .into_iter()
        .filter(|p| here.contains(&p.pid))
        .cloned()
        .collect())
}

pub fn cwds(pids: &[&str]) -> BTreeMap<String, String> {
    if pids.is_empty() {
        return BTreeMap::new();
    }
    let joined = pids.join(",");
    let Ok(out) = Command::new("lsof")
        .args(["-a", "-d", "cwd", "-Fpn", "-p", &joined])
        .output()
    else {
        return BTreeMap::new();
    };
    parse_lsof_cwds(&String::from_utf8_lossy(&out.stdout))
}

pub fn parse_lsof_cwds(text: &str) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    let mut pid = "";
    for line in text.lines() {
        match (line.strip_prefix('p'), line.strip_prefix('n')) {
            (Some(p), _) => pid = p,
            (_, Some(path)) if !pid.is_empty() && !path.is_empty() => {
                found.insert(pid.to_string(), path.to_string());
            }
            _ => {}
        }
    }
    found
}

#[cfg(test)]
#[path = "tests/procs.rs"]
mod tests;

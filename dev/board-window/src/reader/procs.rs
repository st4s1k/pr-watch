// The processes (part 3 of the item): ps's lines as a table, the processes under a runner's tmux session, the ones under
// the tests job, each runner session's label and a ship that runs. It was devboard/hooks/reader/procs.ts.
use crate::error::IoAt;
use crate::Error;
use std::collections::{HashMap, HashSet};
use std::process::Command;

/// ps's command: pid, parent, how long it runs, the command
const PS: [&str; 3] = ["-ax", "-o", "pid=,ppid=,etime=,command="];

#[derive(Clone, Debug, PartialEq)]
pub struct Proc {
    pub pid: String,
    pub ppid: String,
    pub secs: u64,
    pub command: String,
}

/// ps's etime, [[dd-]hh:mm:]ss, in seconds
pub fn etime_secs(etime: &str) -> u64 {
    let (days, rest) = etime.split_once('-').unwrap_or(("", etime));
    let mut parts = [0u64; 3];
    let given: Vec<u64> = rest.split(':').map(|n| n.parse().unwrap_or(0)).collect();
    for (i, n) in given.iter().rev().take(3).enumerate() {
        parts[2 - i] = *n;
    }
    days.parse::<u64>().unwrap_or(0) * 86400 + parts[0] * 3600 + parts[1] * 60 + parts[2]
}

/// How long the process `pid` has run and its command (`ps -o etime=,command= -p`); none when no process runs by that pid
pub fn run_of(pid: &str) -> Option<(u64, String)> {
    let out = Command::new("/bin/ps")
        .args(["-o", "etime=,command=", "-p", pid])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let (etime, command) = text.trim().split_once(char::is_whitespace)?;
    Some((etime_secs(etime), command.trim_start().to_string()))
}

/// ps's lines as processes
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

/// Every process now, or why ps could not say (an empty table would read as "nothing runs")
pub fn ps() -> Result<Vec<Proc>, Error> {
    ps_by("/bin/ps")
}

/// The same with `program` as ps: a program that cannot start, or exits with an error, gives "ps: exit 1: <its last line>"
pub fn ps_by(program: &str) -> Result<Vec<Proc>, Error> {
    let out = Command::new(program).args(PS).output().at("ps")?;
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

/// Every tmux pane now: (its session's name, the pid of its first process); none when tmux runs no session
pub fn panes() -> Vec<(String, String)> {
    let said = Command::new("tmux")
        .args(["list-panes", "-a", "-F", "#{session_name} #{pane_pid}"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    said.lines()
        .filter_map(|l| l.split_once(' '))
        .map(|(session, pid)| (session.to_string(), pid.to_string()))
        .collect()
}

/// The processes a runner started: its tmux sessions' panes and all under them, for each of `sessions` in turn (one tmux
/// call); a session that does not run has none
pub fn trees_of(table: &[Proc], sessions: &[&str]) -> Vec<HashSet<String>> {
    trees_in(table, &panes(), sessions)
}

/// The same with the panes given (`panes()`'s), so a test names its own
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

/// Whether `pid`, a lock's holder, is another's turn: it runs (it is in `table`) and is none of `own`'s processes,
/// whoever runs it (another runner, the tools runner, the release cut)
pub fn holds_elsewhere(table: &[Proc], own: &HashSet<String>, pid: &str) -> bool {
    !pid.is_empty() && !own.contains(pid) && table.iter().any(|p| p.pid == pid)
}

/// `roots` and every process under them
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
                .map(|s| s.to_string()),
        );
    }
    found
}

/// Whether a process's command is the part `name` of the runner: the program's own line, `<path>/prw-dev run <name>`. A line
/// that only holds those words is none: the tmux server's first command, caffeinate's, a session's prompt
pub fn runs(command: &str, name: &str) -> bool {
    let mut words = command.split(' ');
    let program = words.next().unwrap_or_default();
    (program == "prw-dev" || program.ends_with("/prw-dev"))
        && words.next() == Some("run")
        && words.next() == Some(name)
}

/// Whether `pid` runs under the tests job (`prw-dev run tests`), not under an item's own check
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

/// The two words after `prw-dev run live` at the end of a command: the answer file and the label
fn live_of(command: &str) -> Option<(&str, &str)> {
    let (_, tail) = command.rsplit_once("prw-dev run live ")?;
    let mut w = tail.split(' ');
    match (w.next(), w.next(), w.next()) {
        (Some(a), Some(l), None) if !a.is_empty() && !l.is_empty() => Some((a, l)),
        _ => None,
    }
}

/// Each runner session's label (build, fix, doctor, triage), by the pid of its parent: live beside claude names it
pub fn labels(table: &[Proc]) -> HashMap<String, String> {
    let mut named = HashMap::new();
    for p in table {
        if let Some((_, label)) = live_of(&p.command) {
            named.insert(p.ppid.clone(), label.to_string());
        }
    }
    named
}

/// The runner sessions among `pids`: each one's answer file (its steps beside it, in <answer>.live) and its label
pub fn sessions_in(table: &[Proc], pids: &HashSet<String>) -> Vec<(String, String)> {
    let mine = table.iter().filter(|p| pids.contains(&p.pid));
    mine.filter_map(|p| live_of(&p.command))
        .map(|(answer, label)| (answer.to_string(), label.to_string()))
        .collect()
}

/// A ship that runs (prw-dev run ship <sha>) among `pids`: its commit, how long it runs, its pid
pub fn ship_run(table: &[Proc], pids: &HashSet<String>) -> Option<(String, u64, String)> {
    for p in table.iter().filter(|p| pids.contains(&p.pid)) {
        let Some((_, tail)) = p.command.split_once("prw-dev run ship ") else {
            continue;
        };
        let sha: String = tail.chars().take_while(char::is_ascii_hexdigit).collect();
        if (7..=40).contains(&sha.len())
            && !tail[sha.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
        {
            return Some((sha, p.secs, p.pid.clone()));
        }
    }
    None
}

/// The suites an item runs itself: `tests/run.sh` processes that are not under the tests job and work in `dir` (the test
/// checkout; a build session's own runs in the work folder are not it). One `lsof` for all of them, only when some run; a
/// process that has gone by then is left out. It was suites() in devboard/hooks/reader/building.ts
pub fn suites_in(table: &[Proc], dir: &std::path::Path) -> Result<Vec<Proc>, Error> {
    suites_where(table, dir, false)
}

/// The same for the suites the tests job runs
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
    }; // none run, or no test checkout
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

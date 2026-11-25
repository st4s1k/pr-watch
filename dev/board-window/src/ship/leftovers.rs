// The processes a session or a check left behind (it was runner/ts/leftovers.ts and leftoversworld.mjs; the maintainer's item
// doctor-session-leftovers, 2026-11-02: a cargo test ran 1 h 53 min after its build session ended). `leftover` picks them from
// a list of processes; `end` reads the list (lsof, ps) and ends them for real. A session's end
// calls it too (session/world.rs). `inside` is every process in a folder, with a parent or not: the dev side's check asks it
// what a test part left in its temp folder (cmds/check/).
use std::collections::HashMap;
use std::path::Path;
use std::process::Command;

pub struct Proc {
    pub pid: i32,
    pub ppid: i32,
    pub command: String,
    pub cwd: String,
}

/// A list of processes, and what is left of a session among them
pub struct Leftovers(pub Vec<Proc>);

impl Leftovers {
    /// Every process: pid, parent, command, and its folder (lsof)
    pub fn now() -> Leftovers {
        let mut cwd: HashMap<i32, String> = HashMap::new();
        let mut pid = 0;
        for line in Self::out("/usr/sbin/lsof", &["-a", "-d", "cwd", "-Fpn"]).lines() {
            match line.split_at_checked(1) {
                Some(("p", rest)) => pid = rest.parse().unwrap_or(0),
                Some(("n", rest)) => drop(cwd.insert(pid, rest.to_string())),
                _ => {}
            }
        }
        let row = |line: &str| {
            let (pid, rest) = line.trim_start().split_once(' ')?;
            let (ppid, command) = rest.trim_start().split_once(' ')?;
            let pid: i32 = pid.parse().ok()?;
            Some(Proc {
                pid,
                ppid: ppid.parse().ok()?,
                command: command.to_string(),
                cwd: cwd.get(&pid).cloned().unwrap_or_default(),
            })
        };
        Leftovers(
            Self::out("/bin/ps", &["-axww", "-o", "pid=,ppid=,command="])
                .lines()
                .filter_map(row)
                .collect(),
        ) // ww: whole commands in a terminal too
    }

    /// The processes in `dir`: their folder under it, or their command naming `dir/`, whatever their parent; never `me`
    pub fn inside(&self, dir: &str, me: i32) -> Vec<&Proc> {
        let under = format!("{}/", dir.trim_end_matches('/'));
        self.0
            .iter()
            .filter(|p| {
                p.pid > 1
                    && p.pid != me
                    && (format!("{}/", p.cwd).starts_with(&under) || p.command.contains(&under))
            })
            .collect()
    }

    /// The pids to end when a session ends: all inside `dir`, with a parent or not (2026-11-09: 40 shell loops still had a live
    /// parent shell when the sweep looked, and were missed; nothing of a finished session may stay)
    pub fn leftover(&self, dir: &str, me: i32) -> Vec<i32> {
        self.inside(dir, me).into_iter().map(|p| p.pid).collect()
    }

    /// The pids the watchdog ends: no parent (launchd is 1), their folder under `root`, never a tmux server or a `prw-dev`
    pub fn orphans(&self, root: &str, me: i32) -> Vec<i32> {
        let under = format!("{}/", root.trim_end_matches('/'));
        let owned = |p: &Proc| p.command.contains("tmux") || p.command.contains("prw-dev");
        self.0
            .iter()
            .filter(|p| {
                p.pid > 1
                    && p.pid != me
                    && p.ppid == 1
                    && format!("{}/", p.cwd).starts_with(&under)
                    && !owned(p)
            })
            .map(|p| p.pid)
            .collect()
    }

    /// The queue.log line for what was ended ("" when none)
    pub fn ended_line(count: usize, what: &str) -> String {
        match count {
            0 => String::new(),
            1 => format!("  ended 1 leftover process of the {what}"),
            n => format!("  ended {n} leftover processes of the {what}"),
        }
    }

    /// Ends what is left of `what` in `dir` (SIGKILL: a cargo test ignores nothing worth keeping): the queue.log line to say, ""
    /// when none. Never the live tools folder `live`, where the runners themselves run
    pub fn end(dir: &Path, what: &str, live: &Path) -> String {
        let lives =
            !live.as_os_str().is_empty() && (live.starts_with(dir) || dir.starts_with(live));
        if dir.as_os_str().is_empty() || lives {
            return String::new();
        }
        let real = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()); // lsof says the real path (/private/var, not /var)
        let pids = Self::now().leftover(&real.display().to_string(), std::process::id() as i32);
        Self::kill_all(&pids);
        Self::ended_line(pids.len(), what)
    }

    /// The watchdog's second net: ends the orphans under the work folder `root` (the live tools folder is outside it); the line to say
    pub fn end_orphans(root: &Path) -> String {
        let real = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        let pids = Self::now().orphans(&real.display().to_string(), std::process::id() as i32);
        Self::kill_all(&pids);
        Self::ended_line(pids.len(), "work folders that no session owned")
    }

    fn out(program: &str, args: &[&str]) -> String {
        Command::new(program)
            .args(args)
            .output()
            .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
            .unwrap_or_default()
    }

    fn kill_all(pids: &[i32]) {
        for pid in pids {
            // SAFETY: SIGKILL to a process in a finished session's own folder
            unsafe { libc::kill(*pid, libc::SIGKILL) };
        }
    }
}

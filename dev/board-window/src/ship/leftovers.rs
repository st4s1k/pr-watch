use std::collections::HashMap;
use std::path::Path;
use std::process::Command;

pub struct Proc {
    pub pid: i32,
    pub ppid: i32,
    pub command: String,
    pub cwd: String,
}

pub struct Leftovers(pub Vec<Proc>);

impl Leftovers {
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
        )
    }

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

    pub fn below(&self, root: i32) -> Vec<i32> {
        let mut found = vec![root];
        let mut next = 0;
        while next < found.len() {
            let parent = found[next];
            next += 1;
            let kids: Vec<i32> = self
                .0
                .iter()
                .filter(|p| p.ppid == parent && p.pid > 1)
                .map(|p| p.pid)
                .collect();
            found.extend(kids);
        }
        found.remove(0);
        found
    }

    pub fn leftover(&self, dir: &str, me: i32) -> Vec<i32> {
        self.inside(dir, me).into_iter().map(|p| p.pid).collect()
    }

    pub fn orphans(&self, root: &str, me: i32) -> Vec<i32> {
        let under = format!("{}/", root.trim_end_matches('/'));
        let owned = |p: &Proc| {
            let program = p.command.split_whitespace().next().unwrap_or("");
            let name = Path::new(program)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            name.starts_with("tmux") || name == "prw-dev" || name == "pr-watch-session"
        };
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

    pub fn ended_line(count: usize, what: &str) -> String {
        match count {
            0 => String::new(),
            1 => format!("  ended 1 leftover process of the {what}"),
            n => format!("  ended {n} leftover processes of the {what}"),
        }
    }

    pub fn end(dir: &Path, what: &str, live: &Path) -> String {
        let lives =
            !live.as_os_str().is_empty() && (live.starts_with(dir) || dir.starts_with(live));
        if dir.as_os_str().is_empty() || lives {
            return String::new();
        }
        let real = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
        let pids = Self::now().leftover(
            &real.display().to_string(),
            std::process::id().cast_signed(),
        );
        Self::kill_all(&pids);
        Self::ended_line(pids.len(), what)
    }

    pub fn end_orphans(root: &Path) -> String {
        let real = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        let pids = Self::now().orphans(
            &real.display().to_string(),
            std::process::id().cast_signed(),
        );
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
            unsafe { libc::kill(*pid, libc::SIGKILL) };
        }
    }
}

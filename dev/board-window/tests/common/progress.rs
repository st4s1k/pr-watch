// The saved state folders of /progress, tests/progress/<case>/: a tools folder's files (state/, queue/, sessions/, inbox/,
// usage/, home/ with Claude's records, work/), and beside them what stands in for the Mac: ps.txt, panes.txt, now.txt, plan.json
// (what Anthropic answers about the plan, in this Mac's time with no zone; none: no login), releases.txt (tag, time and subjects of the repo's releases, tab
// separated; the log names a commit by its release, {sha:v1.2.3}), expected.txt (the lines printed on the folder, kept as a file; the Usage lines are the Rust ones, checked against node once on the real logs) and, for room, room.json (the figures
// node's gate gave on it). `Case::new` puts the folder in a tools folder of its own above a git repo with those releases.
use super::{commit_at, git, Tools};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Tests run side by side: each case gets a folder of its own
static MADE: AtomicUsize = AtomicUsize::new(0);

/// What stands in for the Mac, not part of the tools folder
const OUTSIDE: [&str; 7] = ["expected.txt", "room.json", "releases.txt", "ps.txt", "panes.txt", "now.txt", "plan.json"];

pub fn source(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/progress").join(name)
}

fn copy(from: &Path, to: &Path, top: bool) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let name = entry.file_name();
        if top && OUTSIDE.iter().any(|o| name == *o) {
            continue;
        }
        let at = to.join(&name);
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &at, false);
        } else {
            fs::copy(entry.path(), at).unwrap();
        }
    }
}

pub struct Case {
    pub tools: Tools,
    pub name: String,
    /// A ps listing of its own, in place of the case's ps.txt
    ps: Option<PathBuf>,
    /// Anthropic's answer of its own, in place of the case's plan.json (a file that is not there: no login)
    plan: Option<PathBuf>,
}

impl Case {
    /// The case `name` in a tools folder of its own, its repo made from releases.txt
    pub fn new(name: &str) -> Case {
        let tools = Tools::new(&format!("progress-{name}-{}", MADE.fetch_add(1, Ordering::Relaxed)));
        copy(&source(name), tools.path(), true);
        let case = Case { tools, name: name.to_string(), ps: None, plan: None };
        let day = case.now().split('T').next().unwrap().to_string();
        let releases = fs::read_to_string(source(name).join("releases.txt")).unwrap();
        let dir = case.tools.path().parent().unwrap().to_path_buf();
        for (n, line) in releases.lines().filter(|l| !l.is_empty()).enumerate() {
            let mut cells = line.split('\t');
            let (tag, time) = (cells.next().unwrap(), cells.next().unwrap());
            let when = format!("{day}T{time}:00");
            for (m, subject) in cells.enumerate() {
                commit_at(&case.tools, &when, subject, &[(&format!("app{n}-{m}.txt"), subject)]);
            }
            git(&dir, &when, &["tag", tag]);
            // the log names a commit by its release: {sha:v1.2.3} is that tag's commit
            let log = case.path().join("state/queue.log");
            if let Ok(text) = fs::read_to_string(&log) {
                fs::write(&log, text.replace(&format!("{{sha:{tag}}}"), &git(&dir, &when, &["rev-parse", "--short=7", tag]))).unwrap();
            }
        }
        case
    }

    /// The same case with the processes of `ps` (ps.txt's lines, as `change` made them) in place of its own
    pub fn with_ps(mut self, change: impl Fn(&str) -> bool) -> Case {
        let text: String = fs::read_to_string(source(&self.name).join("ps.txt")).unwrap().lines().filter(|l| change(l)).map(|l| format!("{l}\n")).collect();
        let file = self.path().join("ps-own.txt");
        fs::write(&file, text).unwrap();
        self.ps = Some(file);
        self
    }

    /// The same case with no login: Anthropic gives no numbers
    pub fn with_no_plan(mut self) -> Case {
        self.plan = Some(self.path().join("no-plan.json"));
        self
    }

    /// The moment the case is read at, "2026-10-31T16:08"
    pub fn now(&self) -> String {
        fs::read_to_string(source(&self.name).join("now.txt")).unwrap().trim().to_string()
    }

    pub fn path(&self) -> &Path {
        self.tools.path()
    }

    /// The lines node printed on it
    pub fn expected(&self) -> String {
        fs::read_to_string(source(&self.name).join("expected.txt")).unwrap()
    }

    /// What stands in for the Mac: the clock, ps, tmux's panes, Claude's home and the work folders
    pub fn env(&self) -> Vec<(&'static str, PathBuf)> {
        let from = source(&self.name);
        vec![
            ("PRW_NOW", PathBuf::from(self.now())),
            ("PRW_PLAN", self.plan.clone().unwrap_or_else(|| from.join("plan.json"))),
            ("PRW_PS", self.ps.clone().unwrap_or_else(|| from.join("ps.txt"))),
            ("PRW_PANES", from.join("panes.txt")),
            ("HOME", self.path().join("home")),
            ("PR_WATCH_WORK", self.path().join("work")),
        ]
    }

    /// `prw-dev progress <tools> <args>` on the case, with its stand-ins
    pub fn run(&self, args: &[&str]) -> Output {
        let mut run = Command::new(env!("CARGO_BIN_EXE_prw-dev"));
        run.arg("progress").arg(self.path()).args(args).env_remove("CLAUDE_CONFIG_DIR");
        for (name, value) in self.env() {
            run.env(name, value);
        }
        run.output().unwrap()
    }

    /// What it printed
    pub fn lines(&self, args: &[&str]) -> String {
        String::from_utf8(self.run(args).stdout).unwrap()
    }
}

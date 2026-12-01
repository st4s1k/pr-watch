use super::{commit_at, git, Tools};
use prw_dev::reader::moment::fill;
use prw_dev::reader::{Kept, Moment};
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

static MADE: AtomicUsize = AtomicUsize::new(0);

const OUTSIDE: [&str; 9] = [
    "expected.txt",
    "room.json",
    "releases.txt",
    "pushes.txt",
    "done.txt",
    "ps.txt",
    "panes.txt",
    "now.txt",
    "plan.json",
];

pub fn source(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/progress")
        .join(name)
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
    ps: Option<PathBuf>,
    plan: Option<PathBuf>,
}

impl Case {
    pub fn new(name: &str) -> Case {
        let tools = Tools::new(&format!(
            "progress-{name}-{}",
            MADE.fetch_add(1, Ordering::Relaxed)
        ));
        copy(&source(name), tools.path(), true);
        let case = Case {
            tools,
            name: name.to_string(),
            ps: None,
            plan: None,
        };
        let day = case.now().split('T').next().unwrap().to_string();
        let releases = fs::read_to_string(source(name).join("releases.txt")).unwrap();
        let dir = case.tools.path().parent().unwrap().to_path_buf();
        for (n, line) in releases.lines().filter(|l| !l.is_empty()).enumerate() {
            let mut cells = line.split('\t');
            let (tag, time) = (cells.next().unwrap(), cells.next().unwrap());
            let when = format!("{day}T{time}:00");
            for (m, subject) in cells.enumerate() {
                commit_at(
                    &case.tools,
                    &when,
                    subject,
                    &[(&format!("app{n}-{m}.txt"), subject)],
                );
            }
            git(&dir, &when, &["tag", tag]);
            let log = case.path().join("state/queue.log");
            if let Ok(text) = fs::read_to_string(&log) {
                fs::write(
                    &log,
                    text.replace(
                        &format!("{{sha:{tag}}}"),
                        &git(&dir, &when, &["rev-parse", "--short=7", tag]),
                    ),
                )
                .unwrap();
            }
        }
        for line in fs::read_to_string(source(name).join("pushes.txt"))
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.is_empty())
        {
            let cells: Vec<&str> = line.split('\t').collect();
            commit_at(
                &case.tools,
                &format!("{day}T{}:00", cells[0]),
                cells[1],
                &[(cells[2], cells[3])],
            );
        }
        case.origin(&dir);
        case.fill_in(&dir);
        case
    }

    fn origin(&self, dir: &Path) {
        let day = self.now().split('T').next().unwrap().to_string();
        let at = format!("{day}T00:00:00");
        git(
            dir,
            &at,
            &["update-ref", "refs/remotes/origin/main", "refs/heads/main"],
        );
        let Ok(done) = fs::read_to_string(source(&self.name).join("done.txt")) else {
            return;
        };
        let main = git(dir, &at, &["symbolic-ref", "--short", "HEAD"]);
        git(dir, &at, &["checkout", "-q", "--orphan", "queue"]);
        git(dir, &at, &["rm", "-rf", "-q", "--ignore-unmatch", "."]);
        for line in done.lines().filter(|l| !l.is_empty()) {
            let cells: Vec<&str> = line.split('\t').collect();
            let (lane, id, time, title, release) =
                (cells[0], cells[1], cells[2], cells[3], cells[4]);
            let sha = git(
                dir,
                &at,
                &[
                    "log",
                    "--format=%h",
                    "--fixed-strings",
                    &format!("--grep={release}"),
                    &main,
                ],
            );
            let path = format!("done/{lane}/{id}.json");
            fs::create_dir_all(dir.join(&path).parent().unwrap()).unwrap();
            fs::write(dir.join(&path), "{}").unwrap();
            let when = format!("{day}T{time}:00");
            git(dir, &when, &["add", &path]);
            git(
                dir,
                &when,
                &[
                    "commit",
                    "-q",
                    "-m",
                    &format!("done: {title} ({})", &sha[..7.min(sha.len())]),
                ],
            );
        }
        git(
            dir,
            &at,
            &[
                "update-ref",
                "refs/remotes/origin/queue",
                "refs/heads/queue",
            ],
        );
        git(dir, &at, &["checkout", "-q", &main]);
    }

    fn fill_in(&self, clone: &Path) {
        let now = Moment::made_up(self.path(), &source(&self.name))
            .zoned
            .timestamp()
            .as_second();
        let from = |dir: &str, only: &dyn Fn(&str) -> bool| -> Vec<PathBuf> {
            let all = fs::read_dir(self.path().join(dir))
                .into_iter()
                .flatten()
                .flatten();
            all.map(|e| e.path())
                .filter(|p| p.file_name().is_some_and(|n| only(&n.to_string_lossy())))
                .collect()
        };
        let files = from("home/.claude/sessions", &|_| true)
            .into_iter()
            .chain(from("state", &|n| n.starts_with("lane-")));
        for file in files {
            fs::write(&file, fill(&fs::read_to_string(&file).unwrap(), clone, now)).unwrap();
        }
    }

    pub fn with_ps(mut self, change: impl Fn(&str) -> bool) -> Case {
        let text: String = fs::read_to_string(source(&self.name).join("ps.txt"))
            .unwrap()
            .lines()
            .filter(|l| change(l))
            .fold(String::new(), |mut out, l| {
                let _ = writeln!(out, "{l}");
                out
            });
        let file = self.path().join("ps-own.txt");
        fs::write(&file, text).unwrap();
        self.ps = Some(file);
        self
    }

    pub fn with_no_plan(mut self) -> Case {
        self.plan = Some(self.path().join("no-plan.json"));
        self
    }

    pub fn now(&self) -> String {
        fs::read_to_string(source(&self.name).join("now.txt"))
            .unwrap()
            .trim()
            .to_string()
    }

    pub fn path(&self) -> &Path {
        self.tools.path()
    }

    pub fn expected(&self) -> String {
        fs::read_to_string(source(&self.name).join("expected.txt")).unwrap()
    }

    pub fn env(&self) -> Vec<(&'static str, PathBuf)> {
        let from = source(&self.name);
        vec![
            ("PRW_NOW", PathBuf::from(self.now())),
            (
                "PRW_PLAN",
                self.plan.clone().unwrap_or_else(|| from.join("plan.json")),
            ),
            (
                "PRW_PS",
                self.ps.clone().unwrap_or_else(|| from.join("ps.txt")),
            ),
            ("PRW_PANES", from.join("panes.txt")),
            ("HOME", self.path().join("home")),
            ("PR_WATCH_WORK", self.path().join("work")),
        ]
    }

    pub fn run(&self, args: &[&str]) -> Output {
        let mut run = Command::new(env!("CARGO_BIN_EXE_prw-dev"));
        run.arg("progress")
            .arg(self.path())
            .args(args)
            .env_remove("CLAUDE_CONFIG_DIR")
            .env("PR_WATCH_TOOLS", self.path());
        for (name, value) in self.env() {
            run.env(name, value);
        }
        run.output().unwrap()
    }

    pub fn lines(&self, args: &[&str]) -> String {
        String::from_utf8(self.run(args).stdout).unwrap()
    }

    pub fn read(&self) -> Value {
        let at = Moment::made_up(self.path(), &source(&self.name));
        let mut read = json!({});
        at.overlay(&mut Kept::default(), &mut read);
        read
    }
}

pub fn saved() -> Value {
    static SAVED: OnceLock<Value> = OnceLock::new();
    SAVED
        .get_or_init(|| {
            let mut read = Case::new("day").read();
            prw_dev::chart::Chart::fill_in(
                &mut read,
                &jiff::tz::TimeZone::get("Europe/Chisinau").expect("the zone"),
            );
            read
        })
        .clone()
}

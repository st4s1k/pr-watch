use super::Tools;
use prw_dev::reader::{Kept, Moment};
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

static MADE: AtomicUsize = AtomicUsize::new(0);

pub fn source(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/progress")
        .join(name)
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
        let dir = tools.path().parent().unwrap();
        prw_dev::dayfixture::DayFixture::build_case(&source(name), dir).unwrap();
        Case {
            tools,
            name: name.to_string(),
            ps: None,
            plan: None,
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
        let mut text = fs::read_to_string(source(&self.name).join("expected.txt")).unwrap();
        if text.contains("{sha:next}") {
            let repo = self.tools.path().parent().unwrap();
            let out = Command::new("git")
                .arg("-C")
                .arg(repo)
                .args(["rev-parse", "--short=7", "next"])
                .output()
                .unwrap();
            assert!(out.status.success());
            let sha = String::from_utf8_lossy(&out.stdout).trim().to_string();
            text = text.replace("{sha:next}", &sha);
        }
        text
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

pub fn load_saved(path: Option<&Path>) -> Value {
    if let Some(value) = path
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
    {
        return value;
    }
    let mut read = Case::new("day").read();
    prw_dev::chart::Chart::fill_in(
        &mut read,
        &jiff::tz::TimeZone::get("Europe/Chisinau").expect("the zone"),
    );
    read
}

pub fn saved() -> Value {
    static SAVED: OnceLock<Value> = OnceLock::new();
    SAVED
        .get_or_init(|| {
            let path = std::env::var_os("PRW_DAY_FIXTURE").map(PathBuf::from);
            load_saved(path.as_deref())
        })
        .clone()
}

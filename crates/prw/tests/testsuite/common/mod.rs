//! What the tests of sessions share: a sandbox with a `claude` (the testkit's fake tty) and a `docker` on its PATH,
//! one watched repo, and the sessions it started ended when it is dropped.
#![allow(dead_code)]
pub mod browser;
pub mod chatworld;
pub mod fixworld;
pub mod ghworld;
pub mod gitworld;
pub mod guardworld;
pub mod jiraworld;
pub mod loopworld;
pub mod pages;
pub mod privateworld;
pub mod reviewsworld;
pub mod server;
pub mod shape;
pub mod switchworld;
pub mod ticketworld;
pub mod usageworld;

use std::path::PathBuf;
use std::sync::OnceLock;

use serde_json::{json, Value};
use testkit::{Run, Sandbox};

pub const PRW: &str = env!("CARGO_BIN_EXE_prw");
pub const DOCKER: &str = "tcp://docker.test:2375";

/// A sandbox with a `claude` and a `docker` on its PATH and one watched repo; ends the sessions it started.
pub struct World {
    pub s: Sandbox,
    /// The clock of every call (`PRW_NOW`); empty: the real one.
    pub now: std::cell::RefCell<String>,
}

impl Drop for World {
    fn drop(&mut self) {
        for session in self.sessions() {
            self.s
                .prw(&["send", session["id"].as_str().unwrap(), "quit"]);
        }
    }
}

/// Auto-fix and Auto-push on for `pr`: a PR of yours first met starts with both off, and these tests need them on.
pub fn auto_on(s: &Sandbox, pr: &str) {
    for name in ["auto_fix", "auto_push"] {
        let run = s.prw(&["switch", pr, name, "on"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }
}

impl World {
    pub fn new(config: &str) -> World {
        World::with(PRW, config)
    }

    /// A world whose `prw` stands alone in a folder, with no `pr-watch-session` beside it: a session cannot start.
    pub fn alone(config: &str) -> World {
        static ALONE: OnceLock<String> = OnceLock::new();
        let prw = ALONE.get_or_init(|| {
            let folder = std::env::temp_dir().join(format!("prw-alone-{}", std::process::id()));
            std::fs::create_dir_all(&folder).unwrap();
            // the fakes stay beside it, the host does not
            let built = std::path::Path::new(PRW).parent().unwrap();
            for one in std::fs::read_dir(built).unwrap().flatten() {
                let name = one.file_name();
                let name_text = name.to_string_lossy();
                if one.path().is_file()
                    && !name_text.starts_with("pr-watch-session")
                    && !name_text.contains('.')
                {
                    let to = folder.join(&name);
                    let _ = std::fs::hard_link(one.path(), &to)
                        .or_else(|_| std::fs::copy(one.path(), &to).map(|_| ()));
                }
            }
            folder.join("prw").to_string_lossy().into_owned()
        });
        World::with(prw, config)
    }

    fn with(prw: &str, config: &str) -> World {
        let s = Sandbox::new(prw);
        s.install("fake-tty", "claude");
        s.install("fake-docker", "docker");
        s.config(config);
        let docker = s.home().join(".docker");
        std::fs::create_dir_all(&docker).unwrap();
        std::fs::write(
            docker.join("config.json"),
            r#"{"currentContext": "colima", "credsStore": "desktop"}"#,
        )
        .unwrap();
        World {
            s,
            now: Default::default(),
        }
    }

    pub fn folder(&self, name: &str) -> PathBuf {
        let folder = self.s.home().join("work").join(name);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    pub fn log(&self, name: &str) -> PathBuf {
        self.s.home().join(format!("{name}.log"))
    }

    /// `prw sessions start <kind> <flags>` with the program's own logs named after `tag`.
    pub fn start(&self, tag: &str, kind: &str, flags: &[&str]) -> Value {
        let (args, log) = (self.log(&format!("{tag}-args")), self.log(tag));
        let mut words = vec!["sessions", "start", kind, "--json"];
        words.extend_from_slice(flags);
        let run = self.run(&tag_env(&args, &log), "", &words);
        assert_eq!(run.code, 0, "{}", run.err);
        run.json()
    }

    /// `prw <words>` with the world's clock and `env` added.
    pub fn run(&self, env: &[(&str, &str)], input: &str, words: &[&str]) -> Run {
        let now = self.now.borrow();
        let mut all = env.to_vec();
        if !now.is_empty() {
            all.push(("PRW_NOW", now.as_str()));
        }
        self.s.prw_with(&all, input, words)
    }

    /// The hook `prw event <id> <word>` as the session's Claude runs it, the hook's JSON on stdin. A host it starts
    /// again writes its launch under `tag`.
    pub fn event(&self, tag: &str, id: &str, word: &str, input: &str) -> Run {
        let (args, log) = (self.log(&format!("{tag}-args")), self.log(tag));
        self.run(&tag_env(&args, &log), input, &["event", id, word])
    }

    /// How the program of the session started under `tag` was started.
    pub fn launched(&self, tag: &str) -> Value {
        self.launches(tag, 1).remove(0)
    }

    /// The first `count` starts of the programs under `tag` (a session started again appends its own).
    pub fn launches(&self, tag: &str, count: usize) -> Vec<Value> {
        let file = self.log(&format!("{tag}-args"));
        // a line counts once it is whole: its newline is written
        let lines = |file: &PathBuf| {
            std::fs::read_to_string(file).map_or(0, |text| text.matches('\n').count())
        };
        assert!(wait(|| lines(&file) >= count), "{tag}: not {count} starts");
        let text = std::fs::read_to_string(file).unwrap();
        text.lines()
            .take(count)
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    /// Every session prw knows, live or ended, as `prw sessions --all --json` gives it.
    pub fn sheet(&self) -> Vec<Value> {
        let run = self.run(&[], "", &["sessions", "--all", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        run.json()["sessions"].as_array().unwrap().clone()
    }

    pub fn state_of(&self, id: &str) -> String {
        let one = self.sheet().into_iter().find(|one| one["id"] == id);
        one.map_or_else(String::new, |one| one["state"].as_str().unwrap().into())
    }

    pub fn sessions(&self) -> Vec<Value> {
        self.s.prw(&["sessions", "--json"]).json()["sessions"]
            .as_array()
            .unwrap()
            .clone()
    }

    pub fn session(&self, id: &str) -> Option<Value> {
        self.sessions().into_iter().find(|one| one["id"] == id)
    }

    /// Claude Code's log of its session `claude`, as it writes it: one JSON entry a line, in a project folder.
    pub fn plant_log(&self, claude: &str, entries: &[Value]) {
        let folder = self.s.home().join(".claude/projects/-work");
        std::fs::create_dir_all(&folder).unwrap();
        let lines: Vec<String> = entries.iter().map(Value::to_string).collect();
        std::fs::write(folder.join(format!("{claude}.jsonl")), lines.join("\n")).unwrap();
    }

    /// The Claude log of the session `id` (the Claude id its record keeps), planted with a prompt and an answer.
    pub fn plant_turns(&self, id: &str) {
        let claude = self.session(id).unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();
        self.plant_log(
            &claude,
            &[
                log_entry("user", json!("Fix the thing")),
                log_entry("assistant", json!("Done.")),
            ],
        );
    }
}

/// One entry of Claude Code's log: `who` (user or assistant) and its message content.
pub fn log_entry(who: &str, content: Value) -> Value {
    json!({"type": who, "timestamp": "2026-11-04T10:00:00.000Z", "message": {"content": content}})
}

pub fn wait(mut done: impl FnMut() -> bool) -> bool {
    let ends = std::time::Instant::now() + std::time::Duration::from_secs(120);
    while std::time::Instant::now() < ends {
        if done() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    false
}

pub fn flag<'a>(args: &'a [Value], name: &str) -> &'a str {
    let at = args
        .iter()
        .position(|arg| arg == name)
        .unwrap_or_else(|| panic!("no {name}: {args:?}"));
    args[at + 1].as_str().unwrap()
}

pub const CONFIG: &str = r#"{"repos": [{"repo": "acme/orders"}], "me": "me",
    "auto_review": {"models": {"fix": {"model": "sonnet", "effort": "high"}}}}"#;

pub fn tag_env<'a>(args: &'a std::path::Path, log: &'a std::path::Path) -> [(&'a str, &'a str); 3] {
    [
        ("FAKE_TTY_ARGS", args.to_str().unwrap()),
        ("FAKE_TTY_LOG", log.to_str().unwrap()),
        ("FAKE_DOCKER_HOST", DOCKER),
    ]
}

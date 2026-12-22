#![allow(dead_code)]
pub mod chatworld;
pub mod fixworld;
pub mod ghworld;
pub mod gitworld;
pub mod guardworld;
pub mod jiraworld;
pub mod loopworld;
pub mod privateworld;
pub mod reviewsworld;
pub mod server;
pub mod shape;
pub mod switchworld;
pub mod term;
pub mod ticketworld;
pub mod usageworld;

use std::path::PathBuf;

use serde_json::{json, Value};
use testkit::{Run, Sandbox};

pub const PRW: &str = env!("CARGO_BIN_EXE_ticket-workflow");
pub const DOCKER: &str = "tcp://docker.test:2375";

pub fn session_id(
    kind: prw_core::session::Kind,
    ticket: &str,
    repo: &str,
    pr: &str,
) -> &'static str {
    let job = prw_sessions::options::Job {
        kind,
        repo,
        pr,
        ticket,
        folder: None,
        input: "",
        short: false,
        pass: prw_sessions::options::Pass::Full,
        model: None,
    };
    Box::leak(job.name().into_boxed_str())
}

pub struct World {
    pub s: Sandbox,
    pub now: std::cell::RefCell<String>,
}

impl Drop for World {
    fn drop(&mut self) {
        if !self.s.may_hold_sessions() {
            return;
        }
        for session in self.sessions() {
            self.s
                .prw(&["send", session["id"].as_str().unwrap(), "quit"]);
        }
    }
}

pub fn auto_on(s: &Sandbox, pr: &str) {
    for name in ["auto_fix", "auto_push"] {
        let run = s.prw(&["switch", pr, name, "on"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }
}

impl World {
    pub fn new(config: &str) -> World {
        World::with(Sandbox::new(PRW), config)
    }

    pub fn alone(config: &str) -> World {
        World::with(Sandbox::alone(PRW), config)
    }

    fn with(s: Sandbox, config: &str) -> World {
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
        let world = World {
            s,
            now: std::cell::RefCell::new(String::new()),
        };
        world.install_session_skills();
        world
    }

    pub fn install_session_skills(&self) {
        for skill in prw_types::paths::SESSION_ONLY {
            let folder = self.s.state().join("session-skills/skills").join(skill);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(
                folder.join("SKILL.md"),
                format!("---\nname: {skill}\n---\n"),
            )
            .unwrap();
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

    pub fn start(&self, tag: &str, kind: &str, flags: &[&str]) -> Value {
        let (args, log) = (self.log(&format!("{tag}-args")), self.log(tag));
        let mut words = vec!["sessions", "start", kind, "--json"];
        words.extend_from_slice(flags);
        let run = self.run(&tag_env(&args, &log), "", &words);
        assert_eq!(run.code, 0, "{}", run.err);
        let said = run.json();
        if let Some(id) = said["id"].as_str() {
            wait(|| self.state_of(id) != "starting");
        }
        said
    }

    pub fn run(&self, env: &[(&str, &str)], input: &str, words: &[&str]) -> Run {
        let now = self.now.borrow();
        let mut all = env.to_vec();
        if !now.is_empty() {
            all.push(("PRW_NOW", now.as_str()));
        }
        self.s.prw_with(&all, input, words)
    }

    pub fn event(&self, tag: &str, id: &str, word: &str, input: &str) -> Run {
        let (args, log) = (self.log(&format!("{tag}-args")), self.log(tag));
        self.run(&tag_env(&args, &log), input, &["event", id, word])
    }

    pub fn reap(&self, tag: &str) {
        let (args, log) = (self.log(&format!("{tag}-args")), self.log(tag));
        let _ = self.run(
            &tag_env(&args, &log),
            "",
            &["sessions", "tell", "orders#0", "x"],
        );
    }

    pub fn reap_at(&self, tag: &str, now: &str) {
        let (args, log) = (self.log(&format!("{tag}-args")), self.log(tag));
        let mut env = tag_env(&args, &log).to_vec();
        env.push(("PRW_NOW", now));
        let _ = self
            .s
            .prw_with(&env, "", &["sessions", "tell", "orders#0", "x"]);
    }

    fn clock_now(&self) -> i64 {
        let now = self.now.borrow();
        if now.is_empty() {
            prw_types::clock::now()
        } else {
            prw_types::clock::parse(&now).unwrap_or_else(prw_types::clock::now)
        }
    }

    pub fn crash_once(&self, tag: &str, id: &str, offset: i64) {
        assert!(wait(|| {
            let _ = self.s.prw(&["send", id, "quit"]);
            self.sessions().iter().all(|one| one["id"] != id)
        }));
        let ended = self.event(tag, id, "end", "");
        assert_eq!(ended.code, 0, "{}{}", ended.out, ended.err);
        let later = prw_types::clock::stamp(self.clock_now() + offset);
        self.reap_at(tag, &later);
    }

    pub fn crash_end(&self, tag: &str, id: &str) {
        self.crash_once(tag, id, 120);
        self.crash_once(tag, id, 240);
        assert_eq!(self.state_of(id), "ended");
    }

    pub fn launched(&self, tag: &str) -> Value {
        self.launches(tag, 1).remove(0)
    }

    pub fn launches(&self, tag: &str, count: usize) -> Vec<Value> {
        let file = self.log(&format!("{tag}-args"));
        let read = || {
            std::fs::read_to_string(&file)
                .unwrap_or_default()
                .lines()
                .filter_map(|line| serde_json::from_str::<Value>(line).ok())
                .filter(|run| run["args"][0] != "-p")
                .collect::<Vec<_>>()
        };
        assert!(wait(|| read().len() >= count), "{tag}: not {count} starts");
        read().into_iter().take(count).collect()
    }

    pub fn sheet(&self) -> Vec<Value> {
        let run = self.run(&[], "", &["sessions", "--all", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        run.json()["sessions"].as_array().unwrap().clone()
    }

    pub fn your_prs_are_reviewed_by_themselves(&self) {
        let path = self.s.state().join("config.json");
        let mut config: Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        config["auto_review"] = json!({"on": true, "mine": {"on": true}, "quiet_minutes": 0});
        self.s.config(&config.to_string());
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

    pub fn plant_log(&self, claude: &str, entries: &[Value]) {
        let work: String = self
            .sheet()
            .into_iter()
            .find(|one| one["claude"] == claude)
            .map_or_else(
                || "/work".into(),
                |one| one["folder"].as_str().unwrap().into(),
            );
        let name: String = work
            .chars()
            .map(|sign| {
                if sign.is_ascii_alphanumeric() {
                    sign
                } else {
                    '-'
                }
            })
            .collect();
        let folder = self.s.home().join(".claude/projects").join(name);
        std::fs::create_dir_all(&folder).unwrap();
        let lines: Vec<String> = entries.iter().map(Value::to_string).collect();
        std::fs::write(folder.join(format!("{claude}.jsonl")), lines.join("\n")).unwrap();
    }

    pub fn plant_turns(&self, id: &str) {
        let claude = self.session(id).unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();
        self.plant_log(
            &claude,
            &[
                log_entry("user", &json!("Fix the thing")),
                log_entry("assistant", &json!("Done.")),
            ],
        );
    }
}

pub fn log_entry(who: &str, content: &Value) -> Value {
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

pub fn quiet_starts(s: &Sandbox) -> usize {
    let text = std::fs::read_to_string(s.home().join("claude-starts.jsonl")).unwrap_or_default();
    let starts: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).expect("a start line"))
        .collect();
    starts.iter().for_each(testkit::assert_quiet_start);
    starts.len()
}

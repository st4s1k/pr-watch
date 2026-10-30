//! Sessions in prw, part 3 end to end: `prw sessions start` starts a session for an owner's job, in a host, with its
//! kind's prompt, model, guard and environment; one record per session in pr-watch.db keeps who owns it. The program
//! in the host is the testkit's fake tty, installed as `claude`; the fake docker answers the current context.
use std::path::{Path, PathBuf};

use serde_json::Value;
use testkit::Sandbox;

const PRW: &str = env!("CARGO_BIN_EXE_prw");
const DOCKER: &str = "tcp://docker.test:2375";

/// A sandbox with a `claude` and a `docker` on its PATH and one watched repo; ends the sessions it started.
struct World {
    s: Sandbox,
    started: std::cell::RefCell<Vec<String>>,
}

impl Drop for World {
    fn drop(&mut self) {
        for id in self.started.borrow().iter() {
            self.s.prw(&["send", id, "quit"]);
        }
    }
}

impl World {
    fn new(config: &str) -> World {
        let s = Sandbox::new(PRW);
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
            started: Default::default(),
        }
    }

    fn folder(&self, name: &str) -> PathBuf {
        let folder = self.s.home().join("work").join(name);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn log(&self, name: &str) -> PathBuf {
        self.s.home().join(format!("{name}.log"))
    }

    /// `prw sessions start <kind> <flags>` with the program's own logs named after `tag`.
    fn start(&self, tag: &str, kind: &str, flags: &[&str]) -> Value {
        let (args, log) = (self.log(&format!("{tag}-args")), self.log(tag));
        let mut words = vec!["sessions", "start", kind, "--json"];
        words.extend_from_slice(flags);
        let run = self.s.prw_with(
            &[
                ("FAKE_TTY_ARGS", args.to_str().unwrap()),
                ("FAKE_TTY_LOG", log.to_str().unwrap()),
                ("FAKE_DOCKER_HOST", DOCKER),
            ],
            "",
            &words,
        );
        assert_eq!(run.code, 0, "{}", run.err);
        let answer = run.json();
        if answer["result"] == "started" {
            self.started
                .borrow_mut()
                .push(answer["id"].as_str().unwrap().into());
        }
        answer
    }

    /// How the program of the session started under `tag` was started.
    fn launched(&self, tag: &str) -> Value {
        let file = self.log(&format!("{tag}-args"));
        assert!(wait(|| file.exists()), "{tag}: the program did not start");
        let text = std::fs::read_to_string(file).unwrap();
        serde_json::from_str(text.lines().next().unwrap()).unwrap()
    }

    fn sessions(&self) -> Vec<Value> {
        self.s.prw(&["sessions", "--json"]).json()["sessions"]
            .as_array()
            .unwrap()
            .clone()
    }

    fn session(&self, id: &str) -> Option<Value> {
        self.sessions().into_iter().find(|one| one["id"] == id)
    }
}

fn wait(mut done: impl FnMut() -> bool) -> bool {
    let ends = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while std::time::Instant::now() < ends {
        if done() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    false
}

fn flag<'a>(args: &'a [Value], name: &str) -> &'a str {
    let at = args
        .iter()
        .position(|arg| arg == name)
        .unwrap_or_else(|| panic!("no {name}: {args:?}"));
    args[at + 1].as_str().unwrap()
}

const CONFIG: &str = r#"{"repos": [{"repo": "acme/orders"}], "me": "me",
    "auto_review": {"models": {"fix": {"model": "sonnet", "effort": "high"}}}}"#;

#[test]
fn a_prs_job_starts_one_session_with_its_kinds_setup_and_messages_reach_its_pr() {
    let w = World::new(CONFIG);
    let folder = w.folder("orders-121");
    let at = folder.to_str().unwrap();

    // A fix job on #121: one session in a host, named by its job, its record naming the PR.
    let fix = w.start(
        "fix121",
        "fix",
        &[
            "--repo", "orders", "--pr", "121", "--ticket", "API-1", "--folder", at,
        ],
    );
    assert_eq!(fix["version"], 1);
    assert_eq!(fix["result"], "started");
    assert_eq!(fix["id"], "fix-API-1-orders-121");
    let listed = w
        .session("fix-API-1-orders-121")
        .expect("it runs in a host");
    assert_eq!(listed["pr"], "orders#121");
    assert_eq!(listed["job"], "fix");
    assert_eq!(listed["kind"], "fix");
    assert_eq!(listed["key"], "API-1");
    assert_eq!(listed["state"], "working");
    let claude_id = listed["claude"].as_str().unwrap();
    assert_eq!(claude_id.len(), 36, "Claude's own session id");

    // Its program: the kind's model and effort, its prompt with the kind's words, the guard as PreToolUse, the
    // attribution off, in its folder, with the current docker context.
    let launched = w.launched("fix121");
    let args = launched["args"].as_array().unwrap();
    assert_eq!(flag(args, "--session-id"), claude_id);
    assert_eq!(flag(args, "--model"), "sonnet");
    assert_eq!(flag(args, "--effort"), "high");
    let prompt = args.last().unwrap().as_str().unwrap();
    assert!(prompt.contains("pr-fix"), "the skill it uses: {prompt}");
    assert!(prompt.contains("orders#121"), "{prompt}");
    let words = w.s.prw(&["guard", "words", "fix"]).out;
    assert!(prompt.contains(&words), "the kind's whole words block");
    let settings: Value = serde_json::from_str(flag(args, "--settings")).unwrap();
    let hook = settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert!(hook.contains(" guard '{"), "the guard: {hook}");
    assert!(hook.contains(r#""kind":"fix""#), "{hook}");
    assert!(hook.contains(at), "its folder is in the limits: {hook}");
    assert_eq!(settings["attribution"]["commit"], "");
    assert_eq!(settings["attribution"]["pr"], "");
    let allowed = settings["permissions"]["allow"].to_string();
    assert!(allowed.contains("Bash(prw fixes-staged:*)"), "{allowed}");
    assert_eq!(
        Path::new(launched["cwd"].as_str().unwrap())
            .canonicalize()
            .unwrap(),
        folder.canonicalize().unwrap()
    );
    assert_eq!(launched["env"]["DOCKER_HOST"], DOCKER);
    let own = launched["env"]["DOCKER_CONFIG"].as_str().unwrap();
    assert!(
        own.starts_with(w.s.state().to_str().unwrap()),
        "its own docker config: {own}"
    );
    let made = std::fs::read_to_string(Path::new(own).join("config.json")).unwrap();
    assert!(
        !made.contains("currentContext") && !made.contains("desktop"),
        "{made}"
    );
    assert_eq!(
        launched["env"]["PR_WATCH_BACKGROUND"],
        "fix-API-1-orders-121"
    );

    // The folder is trusted, so no dialog waits.
    let claude_json = std::fs::read_to_string(w.s.home().join(".claude.json")).unwrap();
    let claude_json: Value = serde_json::from_str(&claude_json).unwrap();
    assert_eq!(claude_json["projects"][at]["hasTrustDialogAccepted"], true);

    // A second job on the same PR starts none.
    let again = w.start(
        "check121",
        "check",
        &["--repo", "orders", "--pr", "121", "--folder", at],
    );
    assert_eq!(again["result"], "has");
    assert_eq!(again["id"], "fix-API-1-orders-121");
    assert_eq!(w.sessions().len(), 1);

    // A message for #121 reaches the session whose record holds #121, not the one of #120.
    let other = w.folder("orders-120");
    let first = w.start(
        "fix120",
        "fix",
        &[
            "--repo",
            "orders",
            "--pr",
            "120",
            "--ticket",
            "API-1",
            "--folder",
            other.to_str().unwrap(),
        ],
    );
    assert_eq!(
        first["id"], "fix-API-1-orders-120",
        "the same ticket, another PR: its own session"
    );
    let told = w.s.prw(&["sessions", "tell", "orders#121", "go on"]);
    assert_eq!(told.code, 0, "{}", told.err);
    assert!(wait(
        || std::fs::read_to_string(w.log("fix121")).is_ok_and(|text| text.contains("go on"))
    ));
    assert!(
        !w.log("fix120").exists()
            || !std::fs::read_to_string(w.log("fix120"))
                .unwrap()
                .contains("go on")
    );
    let nobody = w.s.prw(&["sessions", "tell", "orders#999", "hello"]);
    assert_eq!(nobody.code, 1);

    // A subtask's start leaves its story's record as it is; a second start on the story starts none.
    let story = w.start(
        "plan10",
        "plan",
        &["--repo", "orders", "--ticket", "API-10", "--folder", at],
    );
    assert_eq!(story["result"], "started");
    let before = w.session("plan-API-10-orders").unwrap();
    let subtask = w.start(
        "plan11",
        "plan",
        &["--repo", "orders", "--ticket", "API-11", "--folder", at],
    );
    assert_eq!(subtask["result"], "started");
    assert_eq!(subtask["id"], "plan-API-11-orders");
    assert_eq!(w.session("plan-API-10-orders").unwrap(), before);
    let twice = w.start(
        "plan10b",
        "plan",
        &["--repo", "orders", "--ticket", "API-10", "--folder", at],
    );
    assert_eq!(twice["result"], "has");
    assert_eq!(twice["id"], "plan-API-10-orders");
}

#[test]
fn a_job_over_the_cap_waits_its_turn() {
    let w = World::new(CONFIG);
    let at = w.folder("any");
    let at = at.to_str().unwrap();
    for pr in 1..=4 {
        let one = w.start(
            &format!("c{pr}"),
            "fix",
            &["--repo", "orders", "--pr", &pr.to_string(), "--folder", at],
        );
        assert_eq!(one["result"], "started", "job {pr}");
    }
    let fifth = w.start(
        "c5",
        "fix",
        &["--repo", "orders", "--pr", "5", "--folder", at],
    );
    assert_eq!(fifth["result"], "waits");
    assert_eq!(fifth["live"], 4);
    assert_eq!(fifth["cap"], 4);
    assert_eq!(w.sessions().len(), 4);

    // A session that ends gives its place back.
    w.s.prw(&["send", "fix-orders-1", "quit"]);
    assert!(wait(|| w.session("fix-orders-1").is_none()));
    let sixth = w.start(
        "c5b",
        "fix",
        &["--repo", "orders", "--pr", "5", "--folder", at],
    );
    assert_eq!(sixth["result"], "started");
}

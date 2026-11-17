// The dev chat's hooks act only in the session named pr-watch-dev (devchat.rs): the topic check, the size reminder, the
// open-question check, the settle-due check. A tab of another name is never quizzed from: the guard refuses its AskUserQuestion.
use prw_dev::devchat::DevChat;
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A temp folder with a transcript that names its session, removed at the end
struct World(PathBuf);

impl World {
    fn new(name: &str) -> World {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("devchat-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("dev/state")).unwrap();
        World(dir)
    }

    /// A transcript whose session was named `names`, in that order, padded to `mb`
    fn transcript(&self, names: &[&str], mb: usize) -> String {
        let mut text = String::new();
        for name in names {
            text += &json!({"type": "custom-title", "customTitle": name, "sessionId": "s1"}).to_string();
            text += "\n";
        }
        text += &json!({"type": "user", "message": {"role": "user", "content": "x".repeat(mb * 1_000_000)}}).to_string();
        text += "\n";
        text += &json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": "Shall I push it?"}]}}).to_string();
        let file = self.0.join(format!("{}.jsonl", names.join("-")));
        fs::write(&file, text + "\n").unwrap();
        file.to_string_lossy().into_owned()
    }

    /// The program run with the hook on stdin, HOME this folder (no dev mode set) and the tools folder its dev/: `run`
    /// takes its tools folder from PR_WATCH_TOOLS, else the built one, whose state would remember the last run's reminder
    fn run(&self, exe: &str, args: &[&str], hook: &Value) -> Output {
        let mut child = Command::new(exe)
            .args(args)
            .env("HOME", &self.0)
            .env("PR_WATCH_TOOLS", self.0.join("dev"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(hook.to_string().as_bytes()).unwrap();
        child.wait_with_output().unwrap()
    }

    fn prw(&self, args: &[&str], hook: &Value) -> String {
        let tools = self.0.join("dev").to_string_lossy().into_owned();
        let args: Vec<&str> = args.iter().copied().chain([tools.as_str()]).collect();
        String::from_utf8_lossy(&self.run(env!("CARGO_BIN_EXE_prw-dev"), &args, hook).stdout).into_owned()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_name_is_the_hook_s_own_word_else_the_transcript_s_last_title() {
    let w = World::new("name");
    assert_eq!(DevChat::name(&json!({"session_title": "temp-worker-1"})).as_deref(), Some("temp-worker-1"));
    let renamed = w.transcript(&["temp-worker-1", "pr-watch-dev"], 0);
    assert_eq!(DevChat::name(&json!({"transcript_path": renamed})).as_deref(), Some("pr-watch-dev"));
    assert!(DevChat::is(&json!({"transcript_path": renamed})));
    assert!(DevChat::is(&json!({"session_title": "pr-watch-dev"})));
    assert!(!DevChat::is(&json!({"session_title": "temp-worker-1", "transcript_path": renamed}))); // the hook's word wins
    assert_eq!(DevChat::name(&json!({"transcript_path": "/no/such.jsonl"})), None);
    assert!(!DevChat::is(&json!({})));
}

#[test]
fn the_topic_check_speaks_only_in_the_dev_chat() {
    let w = World::new("topic-check");
    let said = w.prw(&["topics", "check"], &json!({"session_title": "pr-watch-dev"}));
    assert!(said.starts_with("Topic check (") && said.contains("run /settle first"), "{said}");
    assert_eq!(w.prw(&["topics", "check"], &json!({"session_title": "temp-worker-1"})), "");
    assert_eq!(w.prw(&["topics", "check"], &json!({})), "");
}

#[test]
fn the_size_reminder_speaks_only_in_the_dev_chat() {
    let w = World::new("size");
    let worker = json!({"session_id": "s1", "transcript_path": w.transcript(&["temp-worker-1"], 6)});
    assert_eq!(w.prw(&["run", "session-size-reminder"], &worker), "");
    let dev = json!({"session_id": "s2", "transcript_path": w.transcript(&["pr-watch-dev"], 6)});
    assert!(w.prw(&["run", "session-size-reminder"], &dev).contains("/handover"));
    assert_eq!(w.prw(&["run", "session-size-reminder"], &dev), "", "already reminded");
    let kept = fs::read_to_string(w.0.join("dev/state/.session-size-reminded.json")).expect("the World's own state file");
    let kept: Value = serde_json::from_str(&kept).unwrap();
    assert!(kept["s2"].as_f64().is_some_and(|mb| mb >= 6.0), "{kept}");
}

#[test]
fn an_open_choice_goes_back_only_in_the_dev_chat() {
    let w = World::new("open-question");
    let exe = env!("CARGO_BIN_EXE_dev-open-question");
    let worker = json!({"transcript_path": w.transcript(&["temp-worker-1"], 0), "last_assistant_message": "Shall I push it?"});
    assert_eq!(w.run(exe, &[], &worker).status.code(), Some(0));
    let dev = json!({"transcript_path": w.transcript(&["pr-watch-dev"], 0), "last_assistant_message": "Shall I push it?"});
    assert_eq!(w.run(exe, &[], &dev).status.code(), Some(2));
}

#[test]
fn a_tab_of_another_name_never_quizzes_the_maintainer() {
    let quiz = |hook: Value| {
        let mut hook = hook;
        hook["tool_name"] = json!("AskUserQuestion");
        hook["tool_input"] = json!({"questions": []});
        prw_dev::guard::Guard::refusal(&hook)
    };
    let said = quiz(json!({"session_title": "temp-worker-1"})).unwrap();
    assert!(said.starts_with("worker-quiz:") && said.contains("pr-watch-dev"), "{said}");
    assert_eq!(quiz(json!({"session_title": "pr-watch-dev"})), None);
    assert_eq!(quiz(json!({})), None); // a chat with no name is the maintainer's own: it may ask
}

/// The real case of 2026-11-13: rust-file-shape decided at 02:56 (decisions/), its topic still open, no /settle run
fn settle_world(name: &str, state: &str, moved: bool) -> World {
    let w = World::new(name);
    let topic = format!("**Fewer Rust files**\nState: {state}. Opened: 2026-11-13 02:26.\n");
    let folder = if moved { w.0.join("dev/topics/done") } else { w.0.join("dev/topics") };
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("rust-file-shape.md"), topic).unwrap();
    let decisions = "# The code is types with methods.\n\nThen (2026-11-13 02:56, rust-file-shape): a type's file holds its struct and its impls.\n";
    fs::create_dir_all(w.0.join("decisions")).unwrap();
    fs::write(w.0.join("decisions/the-code-is-types-with-methods.md"), decisions).unwrap();
    w
}

fn settle_stop(w: &World, title: &str, active: bool) -> Output {
    let hook = json!({"session_title": title, "stop_hook_active": active, "last_assistant_message": "Queued."});
    w.run(env!("CARGO_BIN_EXE_dev-settle-due"), &[], &hook)
}

#[test]
fn a_decided_topic_not_settled_blocks_the_stop_once() {
    let w = settle_world("due-open", "open", false);
    let out = settle_stop(&w, "pr-watch-dev", false);
    assert_eq!(out.status.code(), Some(2));
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.starts_with("settle-due: rust-file-shape are decided and not settled. Run the settle skill now"), "{said}");
    assert!(said.contains("a new message rides along as carried"), "{said}");
    assert_eq!(settle_stop(&w, "pr-watch-dev", true).status.code(), Some(0), "never twice in a row");
}

#[test]
fn a_topic_set_settled_by_hand_and_left_in_topics_blocks_too() {
    let w = settle_world("due-by-hand", "settled (queued, 03:2x)", false);
    assert_eq!(settle_stop(&w, "pr-watch-dev", false).status.code(), Some(2));
}

#[test]
fn a_settled_and_moved_topic_does_not_block() {
    let w = settle_world("due-moved", "settled", true);
    assert_eq!(settle_stop(&w, "pr-watch-dev", false).status.code(), Some(0));
}

#[test]
fn an_open_topic_nobody_decided_does_not_block() {
    let w = settle_world("due-undecided", "open", false);
    fs::write(w.0.join("decisions/the-code-is-types-with-methods.md"), "# Other.\n\nThen (2026-11-13 02:56, other-topic): x.\n").unwrap();
    assert_eq!(settle_stop(&w, "pr-watch-dev", false).status.code(), Some(0));
    fs::write(w.0.join("decisions/the-code-is-types-with-methods.md"), "Then (2026-11-12 01:00, rust-file-shape): from before it opened.\n").unwrap();
    assert_eq!(settle_stop(&w, "pr-watch-dev", false).status.code(), Some(0));
}

#[test]
fn another_session_never_gets_the_settle_stop() {
    let w = settle_world("due-worker", "open", false);
    assert_eq!(settle_stop(&w, "temp-worker-1", false).status.code(), Some(0));
}

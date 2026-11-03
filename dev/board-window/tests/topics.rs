// `board-window topics start`: the SessionStart hook's open-topics list, /settle's hand-over once, and the "resume"
// typed after /clear. A temp tools folder and a temp CLAUDE_CONFIG_DIR; SETTLE_SENT stands for the typing.
use board_window::topics::{list, open, own_name};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

struct World(PathBuf);

impl World {
    fn new(name: &str) -> World {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("topics-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("dev/topics/done")).unwrap();
        fs::create_dir_all(dir.join("dev/state")).unwrap();
        fs::create_dir_all(dir.join("cfg/sessions")).unwrap();
        fs::write(dir.join("dev/topics/a.md"), "# a\n\nFirst thing. State: open. Opened: 2026-11-01\n").unwrap();
        fs::write(dir.join("dev/topics/b.md"), "# b\n\nSecond thing.\n\nState: waiting. Opened: 2026-11-02\n").unwrap();
        fs::write(dir.join("dev/topics/done/c.md"), "# c\n\nDone.\n\nState: done.\n").unwrap();
        World(dir)
    }
    fn tools(&self) -> PathBuf {
        self.0.join("dev")
    }
    fn sent(&self) -> PathBuf {
        self.0.join("sent.txt")
    }
    fn record(&self, file: &str, json: &str) {
        fs::write(self.0.join("cfg/sessions").join(file), json).unwrap();
    }
    /// The hook run on `stdin`: what it printed
    fn start(&self, stdin: &str) -> String {
        let mut child = Command::new(env!("CARGO_BIN_EXE_board-window"))
            .args(["topics", "start"])
            .arg(self.tools())
            .env("CLAUDE_CONFIG_DIR", self.0.join("cfg"))
            .env("SETTLE_DELAY", "0")
            .env("SETTLE_SENT", self.sent())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(0));
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        serde_json::from_str::<serde_json::Value>(&text).unwrap()["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap()
            .to_string()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn typed(sent: &Path, ms: u64) -> String {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(ms) {
        if let Ok(text) = fs::read_to_string(sent) {
            return text;
        }
        sleep(Duration::from_millis(50));
    }
    String::new()
}

#[test]
fn three_topics_two_open() {
    let w = World::new("three");
    let text = list(&open(&w.tools()));
    assert_eq!(text, "- a: First thing. (open)\n- b: Second thing. (waiting)");
}

#[test]
fn clear_gives_handover_then_list() {
    let w = World::new("handover");
    fs::write(w.tools().join("state/settle-handover.md"), "# Settled: x\n").unwrap();
    let text = w.start(r#"{"source":"clear","session_id":"s1"}"#);
    let (hand, topics) = (text.find("# Settled: x").unwrap(), text.find("Open topics:").unwrap());
    assert!(hand < topics, "{text}");
    assert!(text.contains("types \"resume\" for them"), "{text}");
    assert!(!w.tools().join("state/settle-handover.md").exists());
}

#[test]
fn startup_has_no_resume_words_and_types_nothing() {
    let w = World::new("startup");
    w.record("1.json", r#"{"pid":1,"sessionId":"s1","name":"topic-a"}"#);
    let text = w.start(r#"{"source":"startup","session_id":"s1"}"#);
    assert!(text.contains("- a: First thing. (open)") && !text.contains("resume"), "{text}");
    sleep(Duration::from_secs(1));
    assert!(!w.sent().exists());
}

#[test]
fn clear_types_resume_into_own_name() {
    let w = World::new("resume");
    w.record("7.json", r#"{"pid":7,"sessionId":"s1","name":"topic-a"}"#);
    w.start(r#"{"source":"clear","session_id":"s1"}"#);
    assert_eq!(typed(&w.sent(), 5000), "resume topic-a\n");
}

#[test]
fn own_name_by_parent_pid() {
    let w = World::new("pid");
    w.record("7.json", r#"{"pid":7,"sessionId":"old","name":"topic-a"}"#);
    let dir = w.0.join("cfg/sessions");
    assert_eq!(own_name(&dir, "new", &[3, 7, 9]), "topic-a");
    assert_eq!(own_name(&dir, "new", &[3]), "");
    assert_eq!(own_name(&dir, "old", &[]), "topic-a");
}

/// The UserPromptSubmit hook run on `prompt`: what it printed
fn prompted(w: &World, prompt: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_board-window"))
        .args(["topics", "prompt"])
        .arg(w.tools())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let json = serde_json::json!({ "prompt": prompt }).to_string();
    child.stdin.take().unwrap().write_all(json.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn a_prompt_naming_one_open_topic_titles_the_chat() {
    let w = World::new("prompt");
    fs::write(w.tools().join("topics/overnight.md"), "# overnight\n\nThe night.\n\nState: open. Opened: 2026-11-03\n").unwrap();
    let said: serde_json::Value = serde_json::from_str(&prompted(&w, "settle overnight")).unwrap();
    assert_eq!(said["hookSpecificOutput"]["sessionTitle"], "overnight");
    assert_eq!(said["hookSpecificOutput"]["hookEventName"], "UserPromptSubmit");
    assert_eq!(prompted(&w, "a and overnight"), "", "two topics named");
    assert_eq!(prompted(&w, "nothing here"), "", "none named");
    assert_eq!(prompted(&w, "overnights"), "", "not a whole word");
    assert_eq!(prompted(&w, "not json"), "", "bad input prints nothing");
}

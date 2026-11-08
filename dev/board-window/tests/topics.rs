// `prw-dev topics start`: the SessionStart hook's open-topics list and /settle's hand-over once. A temp tools folder.
use prw_dev::topics::{list, open};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct World(PathBuf);

impl World {
    fn new(name: &str) -> World {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("topics-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("dev/topics/done")).unwrap();
        fs::create_dir_all(dir.join("dev/state")).unwrap();
        fs::write(dir.join("dev/topics/a.md"), "# a\n\nFirst thing. State: open. Opened: 2026-11-01\n").unwrap();
        fs::write(dir.join("dev/topics/b.md"), "# b\n\nSecond thing.\n\nState: waiting. Opened: 2026-11-02\n").unwrap();
        fs::write(dir.join("dev/topics/done/c.md"), "# c\n\nDone.\n\nState: done.\n").unwrap();
        World(dir)
    }
    /// ~/.pr-watch/dev-mode.json of this world's HOME, as mode.sh writes it
    fn set_mode(&self, mode: &str) {
        fs::create_dir_all(self.0.join(".pr-watch")).unwrap();
        fs::write(self.0.join(".pr-watch/dev-mode.json"), format!("{{\"mode\": \"{mode}\"}}")).unwrap();
    }
    fn tools(&self) -> PathBuf {
        self.0.join("dev")
    }
    /// The hook run on `stdin`: what it printed
    fn start(&self, stdin: &str) -> String {
        let mut child = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
            .args(["topics", "start"])
            .arg(self.tools())
            .env("HOME", &self.0)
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
    assert!(text.contains("sends \"resume\""), "{text}");
    assert!(!w.tools().join("state/settle-handover.md").exists());
}

#[test]
fn startup_has_no_resume_words() {
    let w = World::new("startup");
    let text = w.start(r#"{"source":"startup","session_id":"s1"}"#);
    assert!(text.contains("- a: First thing. (open)") && !text.contains("resume"), "{text}");
}

#[test]
fn clear_in_an_away_mode_names_the_mode_its_notes_file_and_no_quiz() {
    for (mode, notes) in [("night", "dev/topics/overnight.md"), ("remote", "dev/topics/away.md"), ("backpack", "dev/topics/away.md")] {
        let w = World::new(&format!("mode-{mode}"));
        w.set_mode(mode);
        let text = w.start(r#"{"source":"clear","session_id":"s1"}"#);
        let line = text.lines().find(|l| l.contains("Dev mode")).unwrap_or_else(|| panic!("{mode}: {text}"));
        assert!(line.contains(&format!("Dev mode is {mode}")) && line.contains(notes) && line.contains("No quiz"), "{line}");
        assert!(text.find("sends \"resume\"").unwrap() < text.find("Dev mode").unwrap(), "{text}");
    }
}

#[test]
fn clear_with_the_mode_off_or_unreadable_says_nothing_of_a_mode() {
    let w = World::new("mode-off");
    assert!(!w.start(r#"{"source":"clear","session_id":"s1"}"#).contains("Dev mode"), "no file");
    w.set_mode("off");
    assert!(!w.start(r#"{"source":"clear","session_id":"s1"}"#).contains("Dev mode"), "off");
    fs::write(w.0.join(".pr-watch/dev-mode.json"), "not json").unwrap();
    assert!(!w.start(r#"{"source":"clear","session_id":"s1"}"#).contains("Dev mode"), "not json");
}

#[test]
fn startup_in_an_away_mode_adds_no_mode_line() {
    let w = World::new("mode-startup");
    w.set_mode("night");
    assert!(!w.start(r#"{"source":"startup","session_id":"s1"}"#).contains("Dev mode"));
}

/// The UserPromptSubmit hook run on `prompt` (it is gone, 2026-11-06): what it printed
fn prompted(w: &World, prompt: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(["topics", "prompt"])
        .arg(w.tools())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let json = serde_json::json!({ "prompt": prompt }).to_string();
    let _ = child.stdin.take().unwrap().write_all(json.as_bytes());
    String::from_utf8_lossy(&child.wait_with_output().unwrap().stdout).to_string()
}

#[test]
fn no_prompt_ever_renames_the_chat() {
    let w = World::new("prompt");
    fs::write(w.tools().join("topics/plan-no-shell.md"), "# plan-no-shell\n\nThe plan.\n\nState: open. Opened: 2026-11-03\n").unwrap();
    fs::write(w.tools().join("topics/away.md"), "# away\n\nNotes.\n\nState: open. Opened: 2026-11-06\n").unwrap();
    for p in ["away mode", "away", "a", "plan-no-shell", "settle plan-no-shell", "nothing here"] {
        assert!(!prompted(&w, p).contains("sessionTitle"), "{p}");
    }
}

#[test]
fn the_mode_notes_files_are_not_listed_as_open_topics() {
    let w = World::new("modes");
    fs::write(w.tools().join("topics/away.md"), "# away\n\nNotes.\n\nState: open. Opened: 2026-11-06\n").unwrap();
    fs::write(w.tools().join("topics/overnight.md"), "# overnight\n\nNotes.\n\nState: open. Opened: 2026-11-05\n").unwrap();
    assert_eq!(list(&open(&w.tools())), "- a: First thing. (open)\n- b: Second thing. (waiting)");
}

#[test]
fn the_list_does_not_say_the_chat_takes_a_name() {
    let w = World::new("noname");
    let text = w.start(r#"{"source":"startup","session_id":"s1"}"#);
    assert!(text.contains("Name one: read only dev/topics/<name>.md.") && !text.contains("takes its name"), "{text}");
}

/// `prw-dev topics list <tools>` on a world: what it printed
fn listed(w: &World) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_prw-dev")).args(["topics", "list"]).arg(w.tools()).output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn the_list_command_puts_waiting_first_then_the_rest_then_one_settled_line() {
    let w = World::new("listcmd");
    fs::write(w.tools().join("topics/d.md"), "# d\n\nFourth.\n\nState: waiting. Opened: 2026-11-03\n").unwrap();
    fs::write(w.tools().join("topics/e.md"), "# e\n\nFifth.\n\nState: settled 2026-11-04. Opened: 2026-11-01\n").unwrap();
    fs::write(w.tools().join("topics/f.md"), "# f\n\nSixth.\n\nState: settled. Opened: 2026-11-01\n").unwrap();
    assert_eq!(
        listed(&w),
        "b: Second thing. (waiting)\nd: Fourth. (waiting)\na: First thing. (open)\nSettled (2): e, f\n"
    );
}

#[test]
fn the_list_command_with_no_settled_topic_prints_no_settled_line() {
    let w = World::new("listnosettled");
    assert_eq!(listed(&w), "b: Second thing. (waiting)\na: First thing. (open)\n");
}

#[test]
fn the_list_command_with_no_topics_says_so() {
    let w = World::new("listnone");
    fs::remove_file(w.tools().join("topics/a.md")).unwrap();
    fs::remove_file(w.tools().join("topics/b.md")).unwrap();
    assert_eq!(listed(&w), "No open topics.\n");
}

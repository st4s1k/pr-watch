use prw_dev::reader::items::Priority;
use prw_dev::topics::{list, open};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct World(PathBuf);

impl World {
    fn new(name: &str) -> World {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("topics-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("dev/topics/done")).unwrap();
        fs::create_dir_all(dir.join("dev/state")).unwrap();
        fs::write(
            dir.join("dev/topics/a.md"),
            "# a\n\nFirst thing. State: open. Opened: 2026-11-01\n",
        )
        .unwrap();
        fs::write(
            dir.join("dev/topics/b.md"),
            "# b\n\nSecond thing.\n\nState: waiting. Opened: 2026-11-02\n",
        )
        .unwrap();
        fs::write(
            dir.join("dev/topics/done/c.md"),
            "# c\n\nDone.\n\nState: done.\n",
        )
        .unwrap();
        World(dir)
    }
    fn set_mode(&self, mode: &str) {
        fs::create_dir_all(self.0.join(".pr-watch")).unwrap();
        fs::write(
            self.0.join(".pr-watch/dev-mode.json"),
            format!("{{\"mode\": \"{mode}\"}}"),
        )
        .unwrap();
    }
    fn tools(&self) -> PathBuf {
        self.0.join("dev")
    }
    fn start(&self, stdin: &str) -> String {
        let text = self.start_raw(stdin, &[]);
        serde_json::from_str::<serde_json::Value>(&text).unwrap()["hookSpecificOutput"]
            ["additionalContext"]
            .as_str()
            .unwrap()
            .to_string()
    }
    fn start_raw(&self, stdin: &str, env: &[(&str, &str)]) -> String {
        let mut child = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
            .args(["topics", "start"])
            .env_remove("PRW_RUNNER")
            .env_remove("PRW_DEV_CHAT")
            .envs(env.iter().copied())
            .env("PR_WATCH_TOOLS", self.tools())
            .arg(self.tools())
            .env("HOME", &self.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(stdin.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(0));
        String::from_utf8_lossy(&out.stdout).to_string()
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
    assert_eq!(
        text,
        "- a: First thing. (open)\n- b: Second thing. (waiting)"
    );
}

#[test]
fn clear_gives_handover_then_list() {
    let w = World::new("handover");
    fs::write(w.tools().join("state/settle-handover.md"), "# Closed: x\n").unwrap();
    let text = w.start(r#"{"source":"clear","session_id":"s1","session_title":"pr-watch-dev"}"#);
    let (hand, topics) = (
        text.find("# Closed: x").unwrap(),
        text.find("Open topics:").unwrap(),
    );
    assert!(hand < topics, "{text}");
    assert!(text.contains("sends \"resume\""), "{text}");
    assert!(!w.tools().join("state/settle-handover.md").exists());
}

fn raw(w: &World, stdin: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(["topics", "start"])
        .env("PR_WATCH_TOOLS", w.tools())
        .arg(w.tools())
        .env("HOME", &w.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    String::from_utf8_lossy(&child.wait_with_output().unwrap().stdout).to_string()
}

#[test]
fn a_clear_in_a_tab_of_another_name_or_none_starts_empty_and_keeps_the_handover() {
    let w = World::new("worker-clear");
    fs::write(w.tools().join("state/settle-handover.md"), "# Closed: x\n").unwrap();
    assert_eq!(
        raw(
            &w,
            r#"{"source":"clear","session_id":"s1","session_title":"temp-worker-1"}"#
        ),
        ""
    );
    assert_eq!(raw(&w, r#"{"source":"clear","session_id":"s1"}"#), "");
    assert!(w.tools().join("state/settle-handover.md").exists());
}

#[test]
fn a_startup_in_a_tab_of_another_name_lists_the_topics_without_the_handover() {
    let w = World::new("worker-startup");
    fs::write(w.tools().join("state/settle-handover.md"), "# Closed: x\n").unwrap();
    let text = w.start(r#"{"source":"startup","session_id":"s1","session_title":"temp-worker-1"}"#);
    assert!(
        text.contains("- a: First thing. (open)") && !text.contains("# Closed: x"),
        "{text}"
    );
    assert!(w.tools().join("state/settle-handover.md").exists());
}

#[test]
fn startup_has_no_resume_words() {
    let w = World::new("startup");
    let text = w.start(r#"{"source":"startup","session_id":"s1"}"#);
    assert!(
        text.contains("- a: First thing. (open)") && !text.contains("resume"),
        "{text}"
    );
}

#[test]
fn clear_in_an_away_mode_names_the_mode_its_notes_file_and_no_quiz() {
    for mode in ["away", "night", "remote", "backpack"] {
        let w = World::new(&format!("mode-{mode}"));
        w.set_mode(mode);
        let text =
            w.start(r#"{"source":"clear","session_id":"s1","session_title":"pr-watch-dev"}"#);
        let line = text
            .lines()
            .find(|l| l.contains("Dev mode"))
            .unwrap_or_else(|| panic!("{mode}: {text}"));
        assert!(
            line.contains(&format!("Dev mode is {mode}"))
                && line.contains(&format!("{}/topics/away.md", w.tools().display())),
            "{line}"
        );
        assert!(
            line.contains("blocker becomes a topic")
                && line.contains("no quiz")
                && line.contains("no push"),
            "{line}"
        );
        assert!(!line.contains("overnight"), "{line}");
        assert!(
            text.find("sends \"resume\"").unwrap() < text.find("Dev mode").unwrap(),
            "{text}"
        );
    }
}

#[test]
fn clear_with_the_mode_off_or_unreadable_says_nothing_of_a_mode() {
    let w = World::new("mode-off");
    assert!(
        !w.start(r#"{"source":"clear","session_id":"s1","session_title":"pr-watch-dev"}"#)
            .contains("Dev mode"),
        "no file"
    );
    for mode in ["normal", "off"] {
        w.set_mode(mode);
        assert!(
            !w.start(r#"{"source":"clear","session_id":"s1","session_title":"pr-watch-dev"}"#)
                .contains("Dev mode"),
            "{mode}"
        );
    }
    fs::write(w.0.join(".pr-watch/dev-mode.json"), "not json").unwrap();
    assert!(
        !w.start(r#"{"source":"clear","session_id":"s1","session_title":"pr-watch-dev"}"#)
            .contains("Dev mode"),
        "not json"
    );
}

#[test]
fn startup_in_an_away_mode_adds_no_mode_line() {
    let w = World::new("mode-startup");
    w.set_mode("night");
    assert!(!w
        .start(r#"{"source":"startup","session_id":"s1"}"#)
        .contains("Dev mode"));
}

fn prompted(w: &World, prompt: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(["topics", "prompt"])
        .env("PR_WATCH_TOOLS", w.tools())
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
    fs::write(
        w.tools().join("topics/plan-no-shell.md"),
        "# plan-no-shell\n\nThe plan.\n\nState: open. Opened: 2026-11-03\n",
    )
    .unwrap();
    fs::write(
        w.tools().join("topics/away.md"),
        "# away\n\nNotes.\n\nState: open. Opened: 2026-11-06\n",
    )
    .unwrap();
    for p in [
        "away mode",
        "away",
        "a",
        "plan-no-shell",
        "settle plan-no-shell",
        "nothing here",
    ] {
        assert!(!prompted(&w, p).contains("sessionTitle"), "{p}");
    }
}

#[test]
fn the_away_notes_file_is_not_listed_as_an_open_topic() {
    let w = World::new("modes");
    fs::write(
        w.tools().join("topics/away.md"),
        "# away\n\nNotes.\n\nState: open. Opened: 2026-11-06\n",
    )
    .unwrap();
    assert_eq!(
        list(&open(&w.tools())),
        "- a: First thing. (open)\n- b: Second thing. (waiting)"
    );
}

#[test]
fn the_agy_handover_note_is_not_listed_as_an_open_topic() {
    let w = World::new("handover");
    fs::write(
        w.tools().join("topics/handover-agy.md"),
        "# Hand-over to agy\n\nUse this when the Claude week ends.\n",
    )
    .unwrap();
    fs::write(
        w.tools().join("topics/away.md"),
        "# away\n\nNotes.\n\nState: open. Opened: 2026-11-06\n",
    )
    .unwrap();
    assert_eq!(
        list(&open(&w.tools())),
        "- a: First thing. (open)\n- b: Second thing. (waiting)"
    );
    assert!(prw_dev::topics::read(&w.tools(), "handover-agy").is_some());
}

#[test]
fn the_list_does_not_say_the_chat_takes_a_name() {
    let w = World::new("noname");
    let text = w.start(r#"{"source":"startup","session_id":"s1"}"#);
    assert!(
        text.contains(&format!(
            "Name one: read only {}/topics/<name>.md.",
            w.tools().display()
        )) && !text.contains("takes its name"),
        "{text}"
    );
}

fn listed(w: &World) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(["topics", "list"])
        .env("PR_WATCH_TOOLS", w.tools())
        .arg(w.tools())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn the_list_command_says_name_and_state_word_then_the_line_waiting_first_then_one_closed_line() {
    let w = World::new("listcmd");
    fs::write(
        w.tools().join("topics/d.md"),
        "# d\n\nFourth.\n\nState: waiting. Opened: 2026-11-03\n",
    )
    .unwrap();
    fs::write(
        w.tools().join("topics/g.md"),
        "# g\n\nA follow up.\n\nState: follow-up (dug; a mockup is owed). Opened: 2026-11-03\n",
    )
    .unwrap();
    fs::write(
        w.tools().join("topics/e.md"),
        "# e\n\nFifth.\n\nState: closed 2026-11-04. Opened: 2026-11-01\n",
    )
    .unwrap();
    fs::write(
        w.tools().join("topics/f.md"),
        "# f\n\nSixth.\n\nState: closed (built). Opened: 2026-11-01\n",
    )
    .unwrap();
    fs::write(
        w.tools().join("topics/h.md"),
        "# h\n\nSeventh.\n\nState: settled, item queued. Opened: 2026-11-01\n",
    )
    .unwrap();
    assert_eq!(
        listed(&w),
        "Open (5)\n\na \u{b7} open\nFirst thing.\n\nb \u{b7} waiting\nSecond thing.\n\nd \u{b7} waiting\nFourth.\n\ng \u{b7} follow-up\nA follow up.\n\nh \u{b7} settled\nSeventh.\n\nClosed (2): e, f\n"
    );
}

#[test]
fn the_list_command_with_no_closed_topic_prints_no_closed_line() {
    let w = World::new("listnoclosed");
    assert_eq!(
        listed(&w),
        "Open (2)\n\na \u{b7} open\nFirst thing.\n\nb \u{b7} waiting\nSecond thing.\n"
    );
}

#[test]
fn the_list_command_cuts_a_long_line_near_90_characters_with_an_ellipsis() {
    let w = World::new("listcut");
    let long = "word ".repeat(40);
    fs::write(
        w.tools().join("topics/a.md"),
        format!("# a\n\n{long}\n\nState: open. Opened: 2026-11-01\n"),
    )
    .unwrap();
    let text = listed(&w);
    let line = text.lines().find(|l| l.starts_with("word")).unwrap();
    assert!(
        line.ends_with('\u{2026}') && line.chars().count() <= 91,
        "{line}"
    );
}

#[test]
fn the_list_command_with_only_closed_topics_prints_just_the_closed_line() {
    let w = World::new("listonlyclosed");
    fs::remove_file(w.tools().join("topics/a.md")).unwrap();
    fs::remove_file(w.tools().join("topics/b.md")).unwrap();
    fs::write(
        w.tools().join("topics/e.md"),
        "# e\n\nFifth.\n\nState: closed. Opened: 2026-11-01\n",
    )
    .unwrap();
    assert_eq!(listed(&w), "Closed (1): e\n");
}

#[test]
fn the_list_command_with_no_topics_says_so() {
    let w = World::new("listnone");
    fs::remove_file(w.tools().join("topics/a.md")).unwrap();
    fs::remove_file(w.tools().join("topics/b.md")).unwrap();
    assert_eq!(listed(&w), "No open topics.\n");
}

#[test]
fn an_asking_topic_with_a_reason_comes_before_open_and_waiting() {
    let w = World::new("listwaitreason");
    fs::write(
        w.tools().join("topics/z.md"),
        "# z\n\nLast by name.\n\nState: asking (for the maintainer's yes). Opened: 2026-11-03\n",
    )
    .unwrap();
    let text = listed(&w);
    let at = |s: &str| text.find(s).unwrap_or_else(|| panic!("no {s} in {text}"));
    assert!(at("z \u{b7} asking") < at("a \u{b7} open"), "{text}");
    assert!(at("a \u{b7} open") < at("b \u{b7} waiting"), "{text}");
}

#[test]
fn the_list_command_with_open_leaves_out_the_closed_line() {
    let w = World::new("listopen");
    fs::write(
        w.tools().join("topics/e.md"),
        "# e\n\nFifth.\n\nState: closed 2026-11-04. Opened: 2026-11-01\n",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(["topics", "list"])
        .env("PR_WATCH_TOOLS", w.tools())
        .arg(w.tools())
        .arg("open")
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "Open (2)\n\na \u{b7} open\nFirst thing.\n\nb \u{b7} waiting\nSecond thing.\n"
    );
}

#[test]
fn a_bold_title_reads_without_stars() {
    let w = World::new("bold");
    fs::write(
        w.tools().join("topics/d.md"),
        "# **Chat tabs**\n\nA **bold** line. State: open.\n",
    )
    .unwrap();
    let d = open(&w.tools())
        .into_iter()
        .find(|t| t.stem == "d")
        .unwrap();
    assert_eq!(
        (d.name.as_str(), d.line.as_str()),
        ("Chat tabs", "A bold line.")
    );
}

#[test]
fn a_high_topic_comes_first_in_the_start_list_and_the_list_command() {
    let w = World::new("high-first");
    fs::write(
        w.tools().join("topics/z.md"),
        "# z\n\nBlocks work.\n\nState: waiting, high (red main). Opened: 2026-11-19\n",
    )
    .unwrap();
    let names: Vec<String> = open(&w.tools()).into_iter().map(|t| t.name).collect();
    assert_eq!(names, ["z", "a", "b"]);
    assert!(list(&open(&w.tools())).starts_with("- z:"));
}

#[test]
fn a_level_is_read_after_the_first_word_only() {
    let w = World::new("level-word");
    let state = |s: &str| {
        fs::write(
            w.tools().join("topics/v.md"),
            format!("# v\n\nLine.\n\nState: {s}. Opened: 2026-11-19\n"),
        )
        .unwrap();
        prw_dev::topics::read(&w.tools(), "v").unwrap().level()
    };
    assert_eq!(state("high"), None);
    assert_eq!(state("waiting, high (x)"), Some(Priority::High));
    assert_eq!(state("waiting, urgent (x)"), Some(Priority::Urgent));
    assert_eq!(state("waiting, VIP (x)"), Some(Priority::High));
    assert_eq!(state("settled. Make it high (job first)"), None);
}

#[test]
fn a_closed_high_topic_does_not_come_first() {
    let w = World::new("high-closed");
    fs::write(
        w.tools().join("topics/z.md"),
        "# z\n\nDone.\n\nState: closed, high (red main). Opened: 2026-11-19\n",
    )
    .unwrap();
    let names: Vec<String> = open(&w.tools()).into_iter().map(|t| t.name).collect();
    assert_eq!(names, ["a", "b", "z"]);
}

#[test]
fn agy_session_start_emits_inject_steps_objects() {
    let w = World::new("agy-start");
    fs::write(w.tools().join("state/settle-handover.md"), "# Closed: x\n").unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(["topics", "start"])
        .env("PR_WATCH_TOOLS", w.tools())
        .arg(w.tools())
        .env("HOME", &w.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            br#"{"conversationId":"c1","session_title":"pr-watch-dev","hookEventName":"SessionStart"}"#,
        )
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json output");
    let msg = v["injectSteps"][0]["systemMessage"]["systemMessage"]
        .as_str()
        .expect("injectSteps[0].systemMessage.systemMessage");
    assert!(msg.contains("# Closed: x"), "{msg}");
    assert!(msg.contains("Open topics:"), "{msg}");
}

#[test]
fn overview_and_list_name_a_topic_without_a_state_as_no_state() {
    let w = World::new("no-state");
    fs::write(w.tools().join("topics/bare.md"), "# bare\n\nJust a note.\n").unwrap();
    let topics = open(&w.tools());
    let listed = list(&topics);
    assert!(
        listed.contains("- bare: Just a note. (no state)"),
        "{listed}"
    );
    let shown = prw_dev::topics::overview(topics, false);
    assert!(shown.contains("bare \u{b7} no state"), "{shown}");
}

#[test]
fn a_runner_start_prints_nothing_but_the_dev_chat_still_gets_the_note() {
    let w = World::new("runner");
    let hook = r#"{"source":"startup","session_id":"s1","session_title":"temp-worker-1"}"#;
    assert_eq!(w.start_raw(hook, &[("PRW_RUNNER", "1")]), "");
    let chat = w.start_raw(hook, &[("PRW_RUNNER", "1"), ("PRW_DEV_CHAT", "1")]);
    assert!(chat.contains("Open topics"), "{chat}");
    assert!(w.start_raw(hook, &[]).contains("Open topics"));
}

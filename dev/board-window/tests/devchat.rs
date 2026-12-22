use jiff::Timestamp;
use prw_dev::devchat::DevChat;
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

struct World(PathBuf);

impl World {
    fn new(name: &str) -> World {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("devchat-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("dev/state")).unwrap();
        World(dir)
    }

    fn transcript(&self, names: &[&str], tokens: u64) -> String {
        let mut text = String::new();
        for name in names {
            text += &json!({"type": "custom-title", "customTitle": name, "sessionId": "s1"})
                .to_string();
            text += "\n";
        }
        text += &json!({"type": "assistant", "isSidechain": false, "message": {"role": "assistant", "usage": {"cache_read_input_tokens": tokens}, "content": [{"type": "text", "text": "Shall I push it?"}]}}).to_string();
        let file = self.0.join(format!("{}.jsonl", names.join("-")));
        fs::write(&file, text + "\n").unwrap();
        file.to_string_lossy().into_owned()
    }

    fn run(&self, exe: &str, args: &[&str], hook: &Value) -> Output {
        let mut child = Command::new(exe)
            .args(args)
            .env("HOME", &self.0)
            .env("PR_WATCH_TOOLS", self.0.join("dev"))
            .env("PRW_PLAN", self.0.join("no-plan.json"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(hook.to_string().as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    }

    fn prw(&self, args: &[&str], hook: &Value) -> String {
        let tools = self.0.join("dev").to_string_lossy().into_owned();
        let args: Vec<&str> = args.iter().copied().chain([tools.as_str()]).collect();
        String::from_utf8_lossy(&self.run(env!("CARGO_BIN_EXE_prw-dev"), &args, hook).stdout)
            .into_owned()
    }
}

impl World {
    fn code(&self, args: &[&str], hook: &Value) -> Option<i32> {
        let tools = self.0.join("dev").to_string_lossy().into_owned();
        let args: Vec<&str> = args.iter().copied().chain([tools.as_str()]).collect();
        self.run(env!("CARGO_BIN_EXE_prw-dev"), &args, hook)
            .status
            .code()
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
    assert_eq!(
        DevChat::name(&json!({"session_title": "temp-worker-1"})).as_deref(),
        Some("temp-worker-1")
    );
    let renamed = w.transcript(&["temp-worker-1", "pr-watch-dev"], 0);
    assert_eq!(
        DevChat::name(&json!({"transcript_path": renamed})).as_deref(),
        Some("pr-watch-dev")
    );
    assert!(DevChat::is(&json!({"transcript_path": renamed})));
    assert!(DevChat::is(&json!({"session_title": "pr-watch-dev"})));
    assert!(!DevChat::is(
        &json!({"session_title": "temp-worker-1", "transcript_path": renamed})
    ));
    assert_eq!(
        DevChat::name(&json!({"transcript_path": "/no/such.jsonl"})),
        None
    );
    assert!(!DevChat::is(&json!({})));
}

#[test]
fn the_size_reminder_speaks_only_in_the_dev_chat() {
    let w = World::new("size");
    let worker =
        json!({"session_id": "s1", "transcript_path": w.transcript(&["temp-worker-1"], 260_000)});
    assert_eq!(w.prw(&["run", "session-size-reminder"], &worker), "");
    let dev =
        json!({"session_id": "s2", "transcript_path": w.transcript(&["pr-watch-dev"], 260_000)});
    assert!(w
        .prw(&["run", "session-size-reminder"], &dev)
        .contains("/handover"));
    assert_eq!(
        w.prw(&["run", "session-size-reminder"], &dev),
        "",
        "already reminded"
    );
    let kept = fs::read_to_string(w.0.join("dev/state/.session-size-reminded.json"))
        .expect("the World's own state file");
    let kept: Value = serde_json::from_str(&kept).unwrap();
    assert_eq!(kept["s2"], 260_000);
}

#[test]
fn the_chat_room_speaks_only_in_the_dev_chat() {
    let w = World::new("chat-room");
    let (dev, worker) = (
        json!({"session_title": "pr-watch-dev"}),
        json!({"session_title": "temp-worker-1"}),
    );
    assert_eq!(
        w.prw(&["run", "chat-room"], &dev),
        "",
        "no reading, nothing to say"
    );
    let at = |hours: i64| {
        Timestamp::now()
            .checked_add(jiff::SignedDuration::from_hours(hours))
            .unwrap()
            .strftime("%Y-%m-%dT%H:%M:%S+00:00")
            .to_string()
    };
    fs::create_dir_all(w.0.join("dev/usage")).unwrap();
    let reading =
        json!({"at": at(1), "window": 10, "window_reset": at(2), "week": 47, "week_reset": at(96)});
    fs::write(w.0.join("dev/usage/usage-live.json"), reading.to_string()).unwrap();
    let said: Value =
        serde_json::from_str(&w.prw(&["run", "chat-room"], &dev)).expect("JSON for the dev chat");
    let note = said["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(
        note.starts_with("now ") && note.contains(" · week: used 47.0 %") && note.contains("room "),
        "{note}"
    );
    assert_eq!(w.prw(&["run", "chat-room"], &worker), "");
    for hook in [&dev, &worker] {
        assert_eq!(w.code(&["run", "chat-room"], hook), Some(0));
    }
}

#[test]
fn any_tab_may_quiz_the_maintainer() {
    let quiz = |hook: Value| {
        let mut hook = hook;
        hook["tool_name"] = json!("AskUserQuestion");
        hook["tool_input"] = json!({"questions": []});
        prw_dev::guard::Guard::refusal(&hook)
    };
    assert_eq!(quiz(json!({"session_title": "temp-worker-1"})), None);
    assert_eq!(quiz(json!({"session_title": "pr-watch-dev"})), None);
    assert_eq!(quiz(json!({})), None);
}

#[test]
fn dev_chat_is_also_a_numbered_name() {
    assert!(DevChat::is(&json!({"session_title": "pr-watch-dev-2"})));
    assert!(!DevChat::is(&json!({"session_title": "pr-watch-dev-"})));
    assert!(!DevChat::is(&json!({"session_title": "pr-watch-dev-x"})));
}

#[test]
fn first_words_for_agy_omits_claude_room_line() {
    use prw_core::cli::Cli;
    let w = World::new("first-words-agy");
    let home = w.0.join("dev");
    let reset = Timestamp::now() + jiff::SignedDuration::from_hours(48);
    fs::create_dir_all(home.join("usage")).unwrap();
    fs::write(
        home.join("usage/usage-live.json"),
        json!({
            "week": 47.0,
            "week_reset": reset.to_string(),
        })
        .to_string(),
    )
    .unwrap();

    let claude_words = DevChat::first_words_for(&w.0, &home, Cli::Claude);
    let agy_words = DevChat::first_words_for(&w.0, &home, Cli::Agy);
    assert!(claude_words.contains("week: used 47.0 %"), "{claude_words}");
    assert!(!agy_words.contains("week: used 47.0 %"), "{agy_words}");
}

#[test]
fn first_words_tells_dev_chat_to_queue_one_fix_bugs_without_asking() {
    use prw_core::cli::Cli;
    let w = World::new("first-words-queuing");
    let home = w.0.join("dev");
    for cli in [Cli::Claude, Cli::Agy] {
        let words = DevChat::first_words_for(&w.0, &home, cli);
        assert!(words.contains("1-fix bugs queue at once"), "{words}");
        assert!(words.contains("UI previews"), "{words}");
    }
}

#[test]
fn first_words_list_the_decisions_as_titles_and_say_how_a_title_finds_its_file() {
    use prw_core::cli::Cli;
    let w = World::new("first-words-decisions");
    let words = DevChat::first_words_for(&w.0, &w.0.join("dev"), Cli::Claude);
    for command in [
        r"sed -n '/\[(Retired/!s/^- \*\*\[\(.*\)\](decisions.*/\1/p' DECISIONS.md",
        r#"grep -lF "<some words of the title>" decisions/*.md"#,
    ] {
        assert!(words.contains(command), "{words}");
    }
    assert!(!words.contains("grep -n"), "{words}");
}

#[test]
fn first_words_week_line_starts_with_the_local_time_now() {
    use prw_core::cli::Cli;
    let w = World::new("first-words-time-now");
    let home = w.0.join("dev");
    let reset = Timestamp::now() + jiff::SignedDuration::from_hours(48);
    fs::create_dir_all(home.join("usage")).unwrap();
    fs::write(
        home.join("usage/usage-live.json"),
        json!({
            "week": 47.0,
            "week_reset": reset.to_string(),
        })
        .to_string(),
    )
    .unwrap();

    let before = jiff::Zoned::now().strftime("%H:%M").to_string();
    let claude_words = DevChat::first_words_for(&w.0, &home, Cli::Claude);
    let after = jiff::Zoned::now().strftime("%H:%M").to_string();
    let week_line = claude_words
        .lines()
        .find(|line| line.contains("week: used 47.0 %"))
        .expect("week line");
    assert!(
        week_line.starts_with(&format!("now {before} · week: used 47.0 %"))
            || week_line.starts_with(&format!("now {after} · week: used 47.0 %")),
        "{week_line} (expected {before} or {after})"
    );
}

fn room_at(home: &std::path::Path, now: Timestamp, reading: Option<&Value>) -> bool {
    let live = home.join("usage/usage-live.json");
    match reading {
        Some(reading) => fs::write(live, reading.to_string()).unwrap(),
        None => {
            let _ = fs::remove_file(live);
        }
    }
    DevChat::claude_has_room(home, now)
}

#[test]
fn claude_has_no_room_while_it_refuses_or_while_the_week_or_the_window_is_full() {
    use prw_dev::reader::sources::Step;
    use prw_dev::session::pool::KeyRest;
    let w = World::new("claude-room");
    let (home, state) = (w.0.join("home"), w.0.join("home/state"));
    fs::create_dir_all(&state).unwrap();
    fs::create_dir_all(home.join("usage")).unwrap();
    let now = Timestamp::from_second(1_800_000_000).unwrap();
    let later = |hours: i64| (now + jiff::SignedDuration::from_hours(hours)).to_string();
    let reading = |week: f64, window: Value, window_reset: Value| json!({"week": week, "week_reset": later(96), "window": window, "window_reset": window_reset});
    let light = reading(7.0, json!(10), json!(later(2)));

    assert!(room_at(&home, now, None), "no reading and no refusal");
    assert!(room_at(&home, now, Some(&light)));
    assert!(!room_at(
        &home,
        now,
        Some(&reading(100.0, json!(10), json!(later(2))))
    ));
    assert!(!room_at(
        &home,
        now,
        Some(&reading(7.0, json!(100), json!(later(2))))
    ));
    assert!(
        room_at(
            &home,
            now,
            Some(&reading(7.0, json!(100), json!(later(-1))))
        ),
        "the window is over"
    );
    assert!(
        room_at(&home, now, Some(&reading(7.0, Value::Null, Value::Null))),
        "a plan with no window"
    );

    let ends = now.as_second() + 3600;
    KeyRest::rest(&state, Step::Subscription, ends, "plan or sign-in", now);
    assert!(!room_at(&home, now, Some(&light)), "refused at 7 %");
    assert!(!room_at(&home, now, None), "refused with no reading");
    let after = Timestamp::from_second(ends + 60).unwrap();
    assert!(
        !room_at(&home, after, Some(&light)),
        "the rest's end is no answer"
    );
    KeyRest::clear(&state, Step::Subscription);
    assert!(room_at(&home, after, Some(&light)), "Claude answered");
}

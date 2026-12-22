use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

struct World(PathBuf);

impl World {
    fn new(name: &str) -> World {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("sizereminder-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("dev/state")).unwrap();
        World(dir)
    }

    fn write_transcript(&self, name: &str, lines: &[String]) -> PathBuf {
        let file = self.0.join(format!("{name}.jsonl"));
        let mut content =
            json!({"type": "custom-title", "customTitle": "pr-watch-dev", "sessionId": name})
                .to_string();
        content.push('\n');
        for line in lines {
            content.push_str(line);
            content.push('\n');
        }
        fs::write(&file, content).unwrap();
        file
    }

    fn run(&self, command: &str, hook: &Value) -> Output {
        let tools = self.0.join("dev").to_string_lossy().into_owned();
        let mut child = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
            .args(["run", command, &tools])
            .env("HOME", &self.0)
            .env("PR_WATCH_TOOLS", self.0.join("dev"))
            .env("PRW_PLAN", self.0.join("no-plan.json"))
            .env_remove("PRW_DEV_CHAT")
            .env_remove("TMUX")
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

    fn remind(&self, session_id: &str, transcript: &Path) -> String {
        let out = self.run(
            "session-size-reminder",
            &json!({"session_id": session_id, "transcript_path": transcript}),
        );
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn compact(&self, title: &str, trigger: &str, transcript: &Path) -> (Option<i32>, String) {
        let out = self.run(
            "compact-hold",
            &json!({
                "session_id": "s1",
                "session_title": title,
                "transcript_path": transcript,
                "hook_event_name": "PreCompact",
                "trigger": trigger,
            }),
        );
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn text_line(bytes: usize) -> String {
    json!({
        "type": "user",
        "message": {"role": "user", "content": "x".repeat(bytes)}
    })
    .to_string()
}

fn answer(tokens: u64) -> String {
    json!({
        "type": "assistant",
        "isSidechain": false,
        "message": {
            "role": "assistant",
            "usage": {
                "input_tokens": 3,
                "cache_creation_input_tokens": 1_200,
                "cache_read_input_tokens": tokens - 2_103,
                "output_tokens": 900
            },
            "content": [{"type": "text", "text": "Done."}]
        }
    })
    .to_string()
}

fn append(file: &Path, line: &str) {
    let mut fh = fs::OpenOptions::new().append(true).open(file).unwrap();
    writeln!(fh, "{line}").unwrap();
}

#[test]
fn the_reminder_counts_the_newest_answer_s_tokens_and_speaks_each_25_thousand() {
    let w = World::new("steps");
    let file = w.write_transcript("s1", &[text_line(1_000_000), answer(249_999)]);
    assert_eq!(w.remind("s1", &file), "");
    append(&file, &answer(260_000));
    let first = w.remind("s1", &file);
    assert!(first.contains("260 thousand tokens"), "{first}");
    assert!(first.contains("367 thousand"), "{first}");
    assert!(first.contains("at the first point"), "{first}");
    assert_eq!(w.remind("s1", &file), "", "already reminded");
    append(&file, &answer(274_999));
    assert_eq!(w.remind("s1", &file), "", "275 thousand is not reached");
    append(&file, &answer(280_000));
    let second = w.remind("s1", &file);
    assert!(second.contains("280 thousand tokens"), "{second}");
    assert!(second.contains("at the first point"), "{second}");
    append(&file, &answer(305_000));
    let third = w.remind("s1", &file);
    assert!(
        third.contains("run /handover yourself in this reply"),
        "{third}"
    );
    assert!(!third.contains("at the first point"), "{third}");
}

#[test]
fn a_big_file_of_a_small_chat_is_silent() {
    let w = World::new("big-file");
    let file = w.write_transcript("s1", &[text_line(6_000_000), answer(100_000)]);
    assert_eq!(w.remind("s1", &file), "");
}

#[test]
fn a_transcript_with_no_usage_line_gives_no_reminder() {
    let w = World::new("no-usage");
    let file = w.write_transcript("s1", &[text_line(6_000_000)]);
    assert_eq!(w.remind("s1", &file), "");
    assert_eq!(w.remind("s1", &w.0.join("none.jsonl")), "");
}

#[test]
fn a_subagent_s_answer_is_not_counted() {
    let w = World::new("sidechain");
    let side = answer(400_000).replace("\"isSidechain\":false", "\"isSidechain\":true");
    assert!(side.contains("\"isSidechain\":true"), "{side}");
    let file = w.write_transcript("s1", &[answer(100_000), side.clone()]);
    assert_eq!(w.remind("s1", &file), "");
    append(&file, &answer(260_000));
    append(&file, &side);
    let said = w.remind("s1", &file);
    assert!(said.contains("260 thousand tokens"), "{said}");
}

#[test]
fn an_api_error_s_empty_usage_and_a_line_cut_short_are_passed_over() {
    let w = World::new("api-error");
    let error = json!({
        "type": "assistant",
        "isSidechain": false,
        "isApiErrorMessage": true,
        "message": {
            "role": "assistant",
            "model": "<synthetic>",
            "usage": {
                "input_tokens": 0,
                "cache_creation_input_tokens": 0,
                "cache_read_input_tokens": 0,
                "output_tokens": 0
            },
            "content": [{"type": "text", "text": "API Error"}]
        }
    })
    .to_string();
    let cut = r#"{"type":"assistant","message":{"usage":{"input_tokens":9"#;
    let file = w.write_transcript("s1", &[answer(260_000), error, cut.to_string()]);
    let said = w.remind("s1", &file);
    assert!(said.contains("260 thousand tokens"), "{said}");
}

#[test]
fn a_chat_that_got_smaller_is_reminded_from_the_first_mark_again() {
    let w = World::new("smaller");
    let file = w.write_transcript("s1", &[answer(300_000)]);
    assert!(w.remind("s1", &file).contains("300 thousand tokens"));
    append(&file, &answer(40_000));
    assert_eq!(w.remind("s1", &file), "");
    append(&file, &answer(255_000));
    let said = w.remind("s1", &file);
    assert!(said.contains("255 thousand tokens"), "{said}");
}

#[test]
fn a_chat_just_compacted_is_not_measured_by_the_answer_before_it() {
    let w = World::new("compacted");
    let boundary = json!({
        "type": "system",
        "subtype": "compact_boundary",
        "compactMetadata": {"trigger": "manual", "preTokens": 370_794, "postTokens": 25_547}
    })
    .to_string();
    let file = w.write_transcript("s1", &[answer(370_794), boundary]);
    assert_eq!(w.remind("s1", &file), "");
}

#[test]
fn an_automatic_compaction_is_held_only_in_a_dev_chat_that_can_still_hand_over() {
    let w = World::new("hold");
    let file = w.write_transcript("s1", &[answer(370_000)]);
    let (code, said) = w.compact("pr-watch-dev", "auto", &file);
    assert_eq!(code, Some(2), "{said}");
    assert_eq!(said.trim_end().lines().count(), 1, "{said}");
    assert!(
        said.contains("held") && said.contains("/handover"),
        "{said}"
    );
    let passed = (Some(0), String::new());
    assert_eq!(w.compact("temp-worker-1", "auto", &file), passed);
    assert_eq!(w.compact("pr-watch-dev", "manual", &file), passed);
    let none = w.0.join("none.jsonl");
    assert_eq!(w.compact("pr-watch-dev", "auto", &none), passed);
    append(&file, &answer(799_999));
    assert_eq!(w.compact("pr-watch-dev", "auto", &file).0, Some(2));
    append(&file, &answer(800_000));
    assert_eq!(w.compact("pr-watch-dev", "auto", &file), passed);
    append(&file, &answer(850_000));
    assert_eq!(w.compact("pr-watch-dev", "auto", &file), passed);
}

#[test]
fn the_prompt_after_a_held_compaction_is_reminded_before_its_next_mark() {
    let w = World::new("after-hold");
    let file = w.write_transcript("s1", &[answer(360_000)]);
    assert!(w.remind("s1", &file).contains("/handover"));
    append(&file, &answer(367_000));
    assert_eq!(w.remind("s1", &file), "", "no new mark");
    assert_eq!(w.compact("pr-watch-dev", "auto", &file).0, Some(2));
    let said = w.remind("s1", &file);
    assert!(said.contains("367 thousand tokens"), "{said}");
    assert_eq!(w.remind("s1", &file), "");
}

#[test]
fn an_agy_chat_is_reminded_by_its_own_token_words() {
    let w = World::new("agy");
    let answer = json!({
        "step_index": 4,
        "source": "MODEL",
        "type": "PLANNER_RESPONSE",
        "status": "DONE",
        "input_tokens": 9_000,
        "cache_read_tokens": 250_000,
        "output_tokens": 1_000,
        "content": "Done."
    })
    .to_string();
    let file = w.write_transcript("a1", &[answer]);
    let out = w.run(
        "session-size-reminder",
        &json!({"conversationId": "a1", "transcriptPath": file}),
    );
    let said: Value = serde_json::from_slice(&out.stdout).expect("agy's JSON");
    assert!(said["injectSteps"].is_array(), "{said}");
    assert!(said.to_string().contains("260 thousand tokens"), "{said}");
}

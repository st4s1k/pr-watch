use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct World(PathBuf);

impl World {
    fn new(name: &str) -> World {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("replycheck-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("dev/state")).unwrap();
        World(dir)
    }

    fn transcript(&self, title: &str, turns: &[(&str, &str)]) -> String {
        let mut lines =
            vec![json!({"type": "custom-title", "customTitle": title, "sessionId": "s1"})];
        for (question, reply) in turns {
            lines.push(json!({"type": "user", "message": {"role": "user", "content": question}}));
            lines.push(json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "tool_use", "id": "t1", "name": "Bash", "input": {}}]}}));
            lines.push(json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": "ok"}]}}));
            lines.push(json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": reply}]}}));
        }
        let file = self.0.join("t.jsonl");
        fs::write(
            &file,
            lines
                .iter()
                .map(|l| l.to_string() + "\n")
                .collect::<String>(),
        )
        .unwrap();
        file.to_string_lossy().into_owned()
    }

    fn turn(&self, messages: &[Option<&str>]) -> (i32, String) {
        let mut lines = vec![
            json!({"type": "custom-title", "customTitle": "pr-watch-dev", "sessionId": "s1"}),
            json!({"type": "user", "message": {"role": "user", "content": "go"}}),
        ];
        for message in messages {
            let block = match message {
                Some(text) => json!({"type": "text", "text": text}),
                None => json!({"type": "tool_use", "id": "t1", "name": "Bash", "input": {}}),
            };
            lines.push(
                json!({"type": "assistant", "message": {"role": "assistant", "content": [block]}}),
            );
            if message.is_none() {
                lines.push(json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": "ok"}]}}));
            }
        }
        let file = self.0.join("turn.jsonl");
        fs::write(
            &file,
            lines
                .iter()
                .map(|l| l.to_string() + "\n")
                .collect::<String>(),
        )
        .unwrap();
        self.check(&json!({"transcript_path": file.to_string_lossy()}))
    }

    fn check(&self, hook: &Value) -> (i32, String) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
            .args(["run", "reply-check"])
            .env("HOME", &self.0)
            .env("PR_WATCH_TOOLS", self.0.join("dev"))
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
        let out = child.wait_with_output().unwrap();
        (
            out.status.code().unwrap(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    fn reply(&self, reply: &str) -> (i32, String) {
        self.check(&json!({"transcript_path": self.transcript("pr-watch-dev", &[("go", reply)])}))
    }
}

#[test]
fn a_bare_pick_is_refused_with_its_sentence() {
    let (code, said) = World::new("bare").reply("Two ways.\n\nMy pick is yes.");
    assert_eq!(code, 2, "{said}");
    assert!(
        said.contains("A pick without its arguments: \"My pick is yes.\"."),
        "{said}"
    );
    assert!(
        said.contains("(because …)") && said.contains("The downside of my pick is that …"),
        "{said}"
    );
}

#[test]
fn a_pick_with_its_reason_and_cost_passes() {
    let w = World::new("full");
    assert_eq!(
        w.reply("My pick is yes, because X. The downside of my pick is that Y.")
            .0,
        0
    );
    assert_eq!(
        w.reply("My pick is yes, because X.\n\nThe downside of my pick is that Y.")
            .0,
        0,
        "the cost in the next paragraph"
    );
}

#[test]
fn the_second_stop_of_a_turn_never_refuses() {
    let w = World::new("active");
    let hook = json!({"transcript_path": w.transcript("pr-watch-dev", &[("go", "My pick is yes.")]), "stop_hook_active": true});
    assert_eq!(w.check(&hook).0, 0);
}

#[test]
fn only_the_last_turn_counts() {
    let w = World::new("earlier");
    let hook = json!({"transcript_path": w.transcript("pr-watch-dev", &[("one", "My pick is yes."), ("two", "Done.")])});
    assert_eq!(w.check(&hook).0, 0);
}

#[test]
fn a_pick_inside_a_code_block_is_skipped() {
    let (code, said) = World::new("code").reply("Example:\n```\nMy pick is yes.\n```\nDone.");
    assert_eq!(code, 0, "{said}");
}

#[test]
fn another_tab_is_never_refused() {
    let w = World::new("worker");
    let hook =
        json!({"transcript_path": w.transcript("temp-worker-1", &[("go", "My pick is yes.")])});
    assert_eq!(w.check(&hook).0, 0);
}

#[test]
fn an_old_bare_pick_is_not_read_again() {
    let (code, said) = World::new("old").turn(&[
        Some("My pick is yes."),
        None,
        Some("My pick is yes, because X. The downside of my pick is that Y."),
    ]);
    assert_eq!(code, 0, "{said}");
}

#[test]
fn a_bare_pick_in_the_last_message_is_refused() {
    let (code, said) = World::new("last").turn(&[
        Some("My pick is yes, because X. The downside of my pick is that Y."),
        None,
        Some("My pick is no."),
    ]);
    assert_eq!(code, 2, "{said}");
    assert!(said.contains("\"My pick is no.\""), "{said}");
}

#[test]
fn a_turn_ending_in_a_tool_call_reads_the_last_text() {
    let (code, said) = World::new("tail").turn(&[Some("My pick is yes."), None]);
    assert_eq!(code, 2, "{said}");
}

#[test]
fn agy_transcript_with_bare_pick_is_refused() {
    let w = World::new("agy");
    let file = w.0.join("agy.jsonl");
    let lines = [
        json!({"type": "USER_INPUT", "source": "USER_EXPLICIT", "content": "go"}),
        json!({"type": "PLANNER_RESPONSE", "source": "MODEL", "content": "My pick is yes."}),
    ];
    fs::write(
        &file,
        lines
            .iter()
            .map(|l| l.to_string() + "\n")
            .collect::<String>(),
    )
    .unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(["run", "reply-check"])
        .env("HOME", &w.0)
        .env("PR_WATCH_TOOLS", w.0.join("dev"))
        .env("PRW_DEV_CHAT", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            json!({"transcriptPath": file.to_string_lossy(), "conversationId": "c1"})
                .to_string()
                .as_bytes(),
        )
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["decision"], "continue");
    assert!(v["reason"]
        .as_str()
        .unwrap_or("")
        .contains("My pick is yes."));
}

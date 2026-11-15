// The dev guard refuses a quiz while the maintainer may be away (src/away.rs): mode away (or the old night, remote, backpack), or a
// turn the settle mod started with "resume" that the maintainer has typed nothing into. The rows are the real shapes
// of this chat's transcript at 2026-11-06 02:47 (00:47Z), when the 02:50 quiz stood still until 09:20.
use prw_dev::away::Away;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::{Command, Stdio};

struct Dir(PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dir(name: &str) -> Dir {
    let d = std::env::temp_dir().join(format!("dev-guard-away-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    Dir(d)
}

fn mode(d: &Dir, m: &str) -> PathBuf {
    let f = d.0.join("dev-mode.json");
    std::fs::write(&f, json!({"mode": m}).to_string()).unwrap();
    f
}

const SETTLE: &str = r#"{"kind":"plugin","name":"settle-mod"}"#;

fn row(kind: &str, extra: Value) -> String {
    let mut r = json!({"type": kind, "timestamp": "2026-11-06T00:47:09.313Z"});
    r.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    r.to_string()
}

// /clear and its caveat from the settle mod, then its "resume" message, then the chat at work
fn resume_turn() -> Vec<String> {
    let settle: Value = serde_json::from_str(SETTLE).unwrap();
    vec![
        row("user", json!({"isMeta": true, "origin": settle, "message": {"role": "user", "content": "<local-command-caveat>The command below was run directly in Claude Code</local-command-caveat>"}})),
        row("user", json!({"origin": settle, "message": {"role": "user", "content": "<command-name>/clear</command-name>"}})),
        row("user", json!({"origin": settle, "promptId": "16e1289a", "message": {"role": "user", "content": "The settle-mod plugin sent a message:\nresume\n\nThis is how Claude Code surfaces a prompt a plugin submits between turns."}})),
        row("assistant", json!({"message": {"role": "assistant", "content": [{"type": "tool_use", "id": "t1", "name": "Bash", "input": {}}]}})),
        row("user", json!({"origin": null, "promptId": "16e1289a", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": "ok"}]}})),
        row("assistant", json!({"message": {"role": "assistant", "content": [{"type": "text", "text": "Checked."}]}})),
    ]
}

fn typed() -> String {
    row("user", json!({"origin": {"kind": "human"}, "promptId": "aaaa1111", "message": {"role": "user", "content": "go on"}}))
}

fn tool_result() -> String {
    row("user", json!({"origin": null, "promptId": "aaaa1111", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t2", "content": "ok"}]}}))
}

fn quiz(d: &Dir, rows: &[String]) -> Value {
    let t = d.0.join("transcript.jsonl");
    std::fs::write(&t, rows.join("\n") + "\n").unwrap();
    json!({"tool_name": "AskUserQuestion", "transcript_path": t, "tool_input": {"questions": [{"question": "Which mode?", "options": []}]}})
}

fn off(d: &Dir) -> PathBuf {
    mode(d, "normal")
}

#[test]
fn the_02_50_quiz_on_the_settle_mods_resume_turn_is_refused_with_the_way_out() {
    let d = dir("resume");
    let why = Away { file: off(&d) }.refusal(&quiz(&d, &resume_turn())).expect("refused");
    assert!(why.starts_with("No quiz: the maintainer may be away (a resume turn)."), "{why}");
    assert!(why.contains("Take your Recommended pick"), "{why}");
    assert!(why.contains("Went with <pick>, <why>"), "{why}");
    assert!(why.contains("dev/topics/") && why.contains("raised at normal"), "{why}");
}

#[test]
fn a_quiz_in_a_turn_the_maintainer_typed_passes_with_mode_normal() {
    let d = dir("typed");
    let mut rows = resume_turn();
    rows.extend([typed(), tool_result()]);
    assert!(Away { file: off(&d) }.refusal(&quiz(&d, &rows)).is_none());
}

#[test]
fn a_typed_message_with_no_origin_counts_as_typed() {
    let d = dir("noorigin");
    let mut rows = resume_turn();
    rows.push(row("user", json!({"promptId": "bbbb2222", "message": {"role": "user", "content": [{"type": "text", "text": "ok"}]}})));
    assert!(Away { file: off(&d) }.refusal(&quiz(&d, &rows)).is_none());
}

#[test]
fn mode_away_and_the_old_night_remote_and_backpack_refuse_a_quiz_even_in_a_typed_turn() {
    let d = dir("modes");
    let rows = [typed(), tool_result()];
    for m in ["away", "night", "remote", "backpack"] {
        let why = Away { file: mode(&d, m) }.refusal(&quiz(&d, &rows)).unwrap_or_default();
        assert!(why.starts_with(&format!("No quiz: the maintainer may be away (mode {m}).")), "{m}: {why}");
        assert!(why.contains("Went with <pick>, <why>"), "{m}: {why}");
        assert!(why.contains("dev/topics/") && why.contains("raised at normal"), "{m}: {why}");
    }
}

#[test]
fn mode_normal_and_the_old_off_pass_a_quiz_in_a_typed_turn() {
    let d = dir("normal");
    let rows = [typed(), tool_result()];
    for m in ["normal", "off"] {
        assert!(Away { file: mode(&d, m) }.refusal(&quiz(&d, &rows)).is_none(), "{m}");
    }
}

#[test]
fn other_modes_a_missing_file_or_a_missing_transcript_pass() {
    let d = dir("pass");
    let rows = [typed()];
    assert!(Away { file: d.0.join("none.json") }.refusal(&quiz(&d, &rows)).is_none());
    std::fs::write(d.0.join("garbage.json"), "{").unwrap();
    assert!(Away { file: d.0.join("garbage.json") }.refusal(&quiz(&d, &rows)).is_none());
    let mut hook = quiz(&d, &rows);
    hook["transcript_path"] = json!("/nonexistent/transcript.jsonl");
    assert!(Away { file: off(&d) }.refusal(&hook).is_none());
}

#[test]
fn only_a_quiz_is_refused() {
    let d = dir("tool");
    let mut hook = quiz(&d, &resume_turn());
    hook["tool_name"] = json!("Bash");
    assert!(Away { file: mode(&d, "away") }.refusal(&hook).is_none());
}

#[test]
fn the_binary_exits_2_on_the_resume_turn_and_0_on_a_typed_one() {
    let d = dir("bin");
    let home = d.0.join("home");
    std::fs::create_dir_all(home.join(".pr-watch")).unwrap();
    std::fs::write(home.join(".pr-watch/dev-mode.json"), r#"{"mode":"normal"}"#).unwrap();
    let run = |hook: &Value| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_dev-guard")).env("HOME", &home).env("TMPDIR", &d.0)
            .stdin(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        std::io::Write::write_all(&mut child.stdin.take().unwrap(), hook.to_string().as_bytes()).unwrap();
        child.wait_with_output().unwrap()
    };
    let out = run(&quiz(&d, &resume_turn()));
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("a resume turn"));
    let mut rows = resume_turn();
    rows.push(typed());
    assert_eq!(run(&quiz(&d, &rows)).status.code(), Some(0));
}

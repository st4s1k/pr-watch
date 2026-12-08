use crate::common::traced;
use prw_dev::cmds::livestream::{self, follow, To};
use prw_dev::cmds::switches::Switches;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

fn folder(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("livestream-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn run(d: &Path, lines: Vec<String>, parent: &str, label: &str) -> (Vec<String>, Vec<f64>) {
    run_on(d, lines, parent, label, false)
}

fn run_on(
    d: &Path,
    lines: Vec<String>,
    parent: &str,
    label: &str,
    by_token: bool,
) -> (Vec<String>, Vec<f64>) {
    let (mut screen, mut spent) = (Vec::new(), Vec::new());
    let at = || "00:31".to_string();
    let mut print = |l: &str| screen.push(l.to_string());
    let mut spend = |usd: f64| spent.push(usd);
    follow(
        lines.into_iter(),
        &d.join("answer.txt"),
        label,
        To {
            live: &d.join("live.log"),
            parent,
            at: &at,
            by_token,
            print: &mut print,
            spend: &mut spend,
        },
    );
    (screen, spent)
}

fn said(blocks: &Value) -> String {
    json!({"type": "assistant", "session_id": "s1", "message": {"content": blocks}}).to_string()
}

fn read(d: &Path, name: &str) -> String {
    fs::read_to_string(d.join(name)).unwrap()
}

fn fixture(name: &str) -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name);
    fs::read_to_string(path)
        .unwrap()
        .split('\n')
        .map(str::to_string)
        .collect()
}

#[test]
fn each_step_is_one_line_and_the_answer_sid_model_and_effort_are_kept() {
    let d = folder("steps");
    let stream = vec![
        json!({"type": "system", "subtype": "init", "session_id": "s1", "model": "claude-opus-5-5", "effort": "xhigh"}).to_string(),
        "not json".to_string(),
        said(&json!([{"type": "text", "text": "  I will   fix\n the read. "}, {"type": "tool_use", "name": "Read", "input": {"file_path": "/w/pr-watch/dev/a.py"}}])),
        said(&json!([{"type": "tool_use", "name": "Bash", "input": {"command": "ls -la", "description": "List files"}},
            {"type": "tool_use", "name": "Grep", "input": {"pattern": "foo", "path": "/x"}},
            {"type": "tool_use", "name": "NotebookEditor", "input": {"a": 1}}])),
        said(&json!([{"type": "text", "text": "x".repeat(200)}])),
        "[1, 2]".to_string(),
        json!({"type": "assistant", "message": 5}).to_string(),
        json!({"type": "result", "result": "Done.\n\nREADY abc build\n", "session_id": "s1"}).to_string(),
    ];
    let (screen, _) = run(&d, stream, "/w", "build");
    let steps = vec![
        "00:31 start  build session".to_string(),
        "00:31 note   I will fix the read.".into(),
        "00:31 read   pr-watch/dev/a.py".into(),
        "00:31 run    List files".into(),
        "00:31 search foo /x".into(),
        "00:31 notebo {\"a\": 1}".into(),
        format!("00:31 note   {}…", "x".repeat(149)),
        "00:31 end    READY abc build".into(),
    ];
    assert_eq!(screen, steps);
    let lines = steps.join("\n") + "\n";
    assert_eq!(read(&d, "answer.txt.live"), lines);
    assert_eq!(read(&d, "live.log"), lines);
    assert_eq!(
        [
            "answer.txt.sid",
            "answer.txt.model",
            "answer.txt.effort",
            "answer.txt"
        ]
        .map(|f| read(&d, f)),
        [
            "s1\n",
            "claude-opus-5-5\n",
            "xhigh\n",
            "Done.\n\nREADY abc build\n\n"
        ]
    );
}

#[test]
fn a_stream_with_no_result_gives_an_empty_answer() {
    let d = folder("none");
    let (screen, _) = run(&d, vec![], "/w", "fix");
    assert_eq!(read(&d, "answer.txt"), "\n");
    let last = screen.last().unwrap();
    assert!(
        last.starts_with("00:31 end") && last.ends_with(" no answer"),
        "{last}"
    );
    assert_eq!(last, "00:31 end    no answer");
    assert_eq!(
        livestream::main(&d, &[]),
        1,
        "no answer file is a wrong call"
    );
}

#[test]
fn an_antigravity_stream_gives_steps_its_id_its_answer_and_its_tokens() {
    let d = folder("agy");
    let lines = fixture("agy-stream.jsonl");
    let first: Value = serde_json::from_str(&lines[0]).unwrap();
    let cwd = first["init"]["cwd"].as_str().unwrap();
    let parent = Path::new(cwd).parent().unwrap().display().to_string();
    let (screen, _) = run(&d, lines.clone(), &parent, "build");
    assert_eq!(
        screen,
        [
            "00:31 start  build session",
            "00:31 run    echo hi",
            "00:31 read   dev/README.md",
            "00:31 end    ready"
        ]
    );
    assert_eq!(
        read(&d, "answer.txt.sid"),
        format!("{}\n", first["conversation_id"].as_str().unwrap())
    );
    let result: Value =
        serde_json::from_str(lines.iter().rfind(|l| !l.is_empty()).unwrap()).unwrap();
    assert_eq!(
        read(&d, "answer.txt"),
        format!("{}\n", result["result"]["response"].as_str().unwrap())
    );
    assert_eq!(
        read(&d, "answer.txt.tokens"),
        format!("{}\n", result["result"]["usage"]["total_tokens"])
    );
}

#[test]
fn an_antigravity_refusal_gives_an_empty_answer_and_its_id() {
    let d = folder("refused");
    let lines = fixture("agy-refused.jsonl");
    let first: Value = serde_json::from_str(&lines[0]).unwrap();
    run(&d, lines, "/w", "build");
    assert_eq!(read(&d, "answer.txt"), "\n");
    assert_eq!(
        read(&d, "answer.txt.sid"),
        format!("{}\n", first["conversation_id"].as_str().unwrap())
    );
}

#[test]
fn only_a_session_on_the_key_counts_its_cost() {
    let mut spent = Vec::new();
    for (i, source) in ["ANTHROPIC_API_KEY", "none"].iter().enumerate() {
        let d = folder(&format!("keyed{i}"));
        let init =
            json!({"type": "system", "subtype": "init", "session_id": "s", "apiKeySource": source})
                .to_string();
        let result = json!({"type": "result", "result": "x", "total_cost_usd": 0.1}).to_string();
        spent.extend(run(&d, vec![init, result], "/w", "build").1);
    }
    assert_eq!(spent, [0.1]);
}

#[test]
fn a_session_on_the_ant_sign_in_counts_its_cost_though_claude_says_no_key() {
    let d = folder("token");
    let init =
        json!({"type": "system", "subtype": "init", "session_id": "s", "apiKeySource": "none"})
            .to_string();
    let result = json!({"type": "result", "result": "x", "total_cost_usd": 0.2}).to_string();
    assert_eq!(run_on(&d, vec![init, result], "/w", "build", true).1, [0.2]);
}

#[test]
fn spend_adds_while_the_switch_is_on_and_keeps_8_days() {
    let state = folder("spend");
    let now: jiff::Timestamp = "2026-10-24T14:00:00Z".parse().unwrap();
    Switches::spend(&state, 0.1, now);
    assert!(
        !state.join("api-credit.json").exists(),
        "nothing is written with the switch off"
    );
    fs::write(state.join("api-key.on"), "x").unwrap();
    for _ in 0..3 {
        Switches::spend(&state, 0.1, now);
    }
    let r: Value =
        serde_json::from_str(&fs::read_to_string(state.join("api-credit.json")).unwrap()).unwrap();
    assert_eq!(r["spent"], 0.3);
    let nine_days: jiff::Timestamp = "2026-10-15T10:00:00Z".parse().unwrap();
    Switches::spend(&state, 0.7, nine_days);
    Switches::spend(&state, 0.5, now);
    let r: Value =
        serde_json::from_str(&fs::read_to_string(state.join("api-credit.json")).unwrap()).unwrap();
    let times: Vec<&str> = r["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["at"].as_str().unwrap())
        .collect();
    assert_eq!(times, ["2026-10-24T14:00:00.000Z"; 4]);
    assert_eq!(r["spent"], 1.5);
}

#[test]
fn a_thinking_block_is_a_think_line() {
    let d = folder("think");
    let (screen, _) = run(
        &d,
        vec![said(
            &json!([{"type": "thinking", "thinking": "Which file  holds it?"}, {"type": "thinking", "thinking": " "}]),
        )],
        "/w",
        "item",
    );
    assert_eq!(screen[1], "00:31 think  Which file holds it?");
    assert_eq!(
        screen.len(),
        3,
        "start, one think, end: an empty block gives no line"
    );
}

#[test]
fn a_step_line_reads_back_as_its_time_word_and_headline() {
    assert_eq!(
        livestream::parse_step("17:16 run    git -C a status --porcelain && b"),
        Some(("17:16", "run", "git -C a status --porcelain && b"))
    );
    assert_eq!(
        livestream::parse_step("17:14 start  build session"),
        Some(("17:14", "start", "build session"))
    );
    assert_eq!(
        livestream::parse_step("17:14 think"),
        Some(("17:14", "think", "")),
        "a word with no headline"
    );
    assert_eq!(livestream::parse_step("no time here"), None);
    assert_eq!(livestream::parse_step(""), None);
}

#[test]
fn agy_edit_file_and_write_file_show_as_edits() {
    use prw_core::cli::Cli;

    let provider = Cli::Agy.provider();
    let parse_tool = |tool: &str| {
        provider
            .parse_stream_line(
                &json!({
                    "event": "step_update",
                    "step_update": {
                        "step_type": "tool",
                        "state": "ACTIVE",
                        "tool_name": tool,
                        "tool_info": { "parameters": {} }
                    }
                })
                .to_string(),
                "/w",
            )
            .unwrap()
            .steps[0]
            .kind
            .clone()
    };
    assert_eq!(parse_tool("edit_file"), "edit");
    assert_eq!(parse_tool("write_file"), "edit");
    assert_eq!(parse_tool("run_command"), "run");
    assert_eq!(parse_tool("schedule"), "schedule");
    let d = folder("agy-edits");
    let step = |tool: &str, path: &str| {
        json!({
            "event": "step_update",
            "step_update": {
                "step_type": "tool",
                "state": "ACTIVE",
                "tool_name": tool,
                "tool_info": { "parameters": { "Path": path } }
            }
        })
        .to_string()
    };
    let lines = vec![
        step("edit_file", "/w/pr-watch/dev/a.rs"),
        step("write_file", "/w/pr-watch/dev/b.rs"),
    ];
    let (screen, _) = run(&d, lines, "/w", "build");
    assert_eq!(
        screen,
        [
            "00:31 start  build session",
            "00:31 edit   pr-watch/dev/a.rs",
            "00:31 edit   pr-watch/dev/b.rs",
            "00:31 end    no answer",
        ]
    );
}

#[test]
fn a_claude_stream_writes_a_stream_span_with_turns_tokens_and_cost() {
    let d = folder("span");
    let init = json!({"type": "system", "subtype": "init", "session_id": "s1", "model": "claude-opus-5-5"}).to_string();
    let result = json!({"type": "result", "result": "x", "session_id": "s1", "num_turns": 7, "total_cost_usd": 1.5,
        "modelUsage": {
            "claude-opus-5-5": {"inputTokens": 10, "outputTokens": 20, "cacheReadInputTokens": 300, "cacheCreationInputTokens": 40},
            "claude-haiku-5-5": {"inputTokens": 1, "outputTokens": 2, "cacheReadInputTokens": 3, "cacheCreationInputTokens": 4}},
        "usage": {"input_tokens": 999}})
    .to_string();
    let (_, lines) = traced("claude-stream", || {
        run(&d, vec![init, result], "/w", "build")
    });
    let [line] = lines.as_slice() else {
        panic!("{lines:?}")
    };
    assert_eq!(line.name, "stream");
    assert_eq!(
        Value::Object(line.fields.clone()),
        json!({"session": "answer", "sid": "s1", "model": "claude-opus-5-5", "turns": 7, "tokens_in": 11,
            "tokens_out": 22, "cache_read": 303, "cache_write": 44, "tokens": 380, "usd": 1.5})
    );
}

#[test]
fn an_antigravity_stream_writes_its_tokens_and_turns() {
    let d = folder("agy-span");
    let (_, lines) = traced("agy-stream", || {
        run(&d, fixture("agy-stream.jsonl"), "/w", "build")
    });
    let [line] = lines.as_slice() else {
        panic!("{lines:?}")
    };
    assert_eq!(line.fields["tokens"], 28638);
    assert_eq!(line.fields["turns"], 1);
    assert_eq!(line.fields["tokens_in"], 28505);
    assert_eq!(line.fields["tokens_out"], 133);
}

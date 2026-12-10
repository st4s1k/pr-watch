use crate::common::traced;
use prw_dev::cmds::agentspan::AgentSpan;
use prw_dev::cmds::replycheck::ReplyCheck;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn transcript(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name);
    fs::read_to_string(path).unwrap()
}

#[test]
fn a_reply_span_takes_its_tokens_from_a_fixed_transcript() {
    let hook = json!({"session_id": "s1"});
    let (bare, lines) = traced("reply-span", || {
        ReplyCheck::checked(&hook, &transcript("trace-reply.jsonl"))
    });
    assert_eq!(bare.len(), 1);
    let [reply] = lines.as_slice() else {
        panic!("{lines:?}")
    };
    assert_eq!(reply.name, "reply");
    let mut fields = reply.fields.clone();
    let usd = fields.remove("usd").and_then(|usd| usd.as_f64());
    assert!(usd.is_some_and(|usd| usd > 0.0), "{usd:?}");
    assert_eq!(
        Value::Object(fields),
        json!({"sid": "s1", "turns": 2, "tokens_in": 30, "tokens_out": 300, "cache_read": 3000,
            "cache_write": 50, "tokens": 3380, "took_s": 30, "verdict": "bare 1"})
    );
}

#[test]
fn an_agent_span_takes_its_tokens_from_a_fixed_agent_transcript() {
    let hook = json!({"session_id": "s1", "agent_type": "Explore", "agent_id": "a7",
        "transcript_path": "/p/s1.jsonl"});
    assert_eq!(
        AgentSpan::transcript_of(&hook).as_deref(),
        Some("/p/s1/subagents/agent-a7.jsonl")
    );
    let ((), lines) = traced("agent-span", || {
        AgentSpan::write(&hook, &transcript("trace-agent.jsonl"));
    });
    let [agent] = lines.as_slice() else {
        panic!("{lines:?}")
    };
    assert_eq!(agent.name, "agent");
    let mut fields = agent.fields.clone();
    fields.remove("usd");
    assert_eq!(
        Value::Object(fields),
        json!({"sid": "s1", "agent_type": "Explore", "agent_id": "a7", "turns": 2, "tokens_in": 12,
            "tokens_out": 120, "cache_read": 1200, "cache_write": 12, "tokens": 1344, "took_s": 120})
    );
}

#[test]
fn reply_check_does_not_double_count_on_second_stop() {
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("reply-last-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let hook = json!({"session_id": "s1"});
    let first_text = transcript("trace-reply.jsonl");

    let (_, lines1) = traced("reply-stop-1", || {
        ReplyCheck::checked_at(&hook, &first_text, &dir)
    });
    assert_eq!(lines1.len(), 1);
    assert_eq!(lines1[0].fields["tokens"], json!(3380));

    let (bare2, lines2) = traced("reply-stop-2", || {
        ReplyCheck::checked_at(&hook, &first_text, &dir)
    });
    assert_eq!(bare2, Vec::<String>::new());
    assert!(lines2.is_empty(), "second Stop logged again: {lines2:?}");

    let third_text = format!(
        "{first_text}\n{}",
        r#"{"type":"assistant","timestamp":"2026-12-08T10:02:00.000Z","requestId":"rm3","message":{"id":"m3","role":"assistant","model":"claude-opus-5-5","content":[{"type":"text","text":"All done."}],"usage":{"input_tokens":5,"output_tokens":50,"cache_read_input_tokens":500,"cache_creation_input_tokens":0}}}"#
    );
    let (_, lines3) = traced("reply-stop-3", || {
        ReplyCheck::checked_at(&hook, &third_text, &dir)
    });
    assert_eq!(lines3.len(), 1);
    assert_eq!(lines3[0].fields["turns"], json!(1));
    assert_eq!(lines3[0].fields["tokens"], json!(555));
    let _ = fs::remove_dir_all(&dir);
}

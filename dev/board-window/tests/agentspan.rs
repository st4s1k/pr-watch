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

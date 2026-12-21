use std::fs;

use prw_core::cli::Cli;
use prw_core::session::Kind;
use prw_store::store;
use prw_types::clock;
use prw_types::statedir::StateDir;
use prw_types::{ConversationId, SessionId};
use prw_usage::share::Passes;
use serde_json::json;

use super::*;
use crate::record::Record;

#[test]
fn restarted_session_keeps_its_first_part_from_since() {
    let dir = std::env::temp_dir().join(format!("prw-sessions-usage-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let claude = dir.join("claude");
    let project = claude.join("projects").join("-work-restarted");
    fs::create_dir_all(&project).unwrap();
    std::env::set_var("CLAUDE_CONFIG_DIR", &claude);

    let state_dir = StateDir::new(dir.join("state"));
    fs::create_dir_all(dir.join("state")).unwrap();
    let mut conn = store::open(&state_dir.db()).unwrap();

    let now = clock::now();
    let first_start = now - 600;
    let restart_at = now - 200;

    let mut rec = Record::new("review-restarted-1".parse::<SessionId>().unwrap());
    rec.kind = Kind::Review;
    rec.cli = Cli::Claude;
    rec.conversation = Some("conv-restart".parse::<ConversationId>().unwrap());
    rec.folder = "/work/restarted".into();
    rec.since = first_start;
    rec.began = restart_at;
    rec.restarted = true;
    rec.state = "working".into();
    Record::claim(&mut conn, &rec, false).unwrap();

    let line = |id: &str, at: i64| {
        json!({
            "requestId": format!("req-{id}"),
            "timestamp": clock::stamp(at),
            "message": {
                "id": format!("msg-{id}"),
                "model": "claude-opus-4",
                "usage": { "output_tokens": 20 }
            }
        })
        .to_string()
    };
    fs::write(
        project.join("conv-restart.jsonl"),
        format!(
            "{}\n{}\n",
            line("before", first_start + 50),
            line("after", restart_at + 50)
        ),
    )
    .unwrap();

    let passes = SessionUsage::passes(&conn).unwrap();
    assert_eq!(passes.len(), 1);
    assert_eq!(passes[0].began, first_start);
    assert_eq!(passes[0].folder, "/work/restarted");

    let resolved = Passes::of_since(&passes, i64::MIN);
    assert!((resolved.units_of(&passes[0]) - 200.0).abs() < 0.01);

    drop(conn);
    let _ = fs::remove_dir_all(&dir);
}

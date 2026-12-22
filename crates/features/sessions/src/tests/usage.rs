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

fn put(conn: &mut Db, id: &str, conversation: &str, state: &str, since: i64) {
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, cli)
             VALUES (?1, 'review', '', '', '', '', ?2, ?3, ?4, '/work/unread', 'claude')",
            prw_store::store::params![id, conversation, since, state],
        )
    })
    .unwrap();
}

#[test]
fn an_ended_session_that_cannot_be_read_stays_in_the_sums_and_does_not_run() {
    let dir = std::env::temp_dir().join(format!("prw-sessions-unread-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let project = dir.join("claude").join("projects").join("-work-unread");
    fs::create_dir_all(&project).unwrap();
    std::env::set_var("CLAUDE_CONFIG_DIR", dir.join("claude"));
    let mut conn = store::open(std::path::Path::new(":memory:")).unwrap();
    let since = clock::now() - 600;
    for (id, state) in [("good", "working"), ("bad", "ended")] {
        put(&mut conn, id, &format!("conv-{id}"), state, since);
        let line = json!({
            "requestId": format!("req-{id}"),
            "timestamp": clock::stamp(since + 50),
            "message": {
                "id": format!("msg-{id}"),
                "model": "claude-opus-4",
                "usage": { "output_tokens": 20 }
            }
        });
        fs::write(
            project.join(format!("conv-{id}.jsonl")),
            format!("{line}\n"),
        )
        .unwrap();
    }
    let total = |conn: &Db| {
        let passes = Passes::of_since(&SessionUsage::passes(conn).unwrap(), since);
        let open: Vec<String> = passes.open().map(|pass| pass.claude.clone()).collect();
        (passes.total(since), open)
    };
    let (readable, _) = total(&conn);
    assert!(readable > 0.0);
    conn.write(|tx| tx.exec("UPDATE sessions SET kind = 'unread' WHERE id = 'bad'", []))
        .unwrap();

    let (unread, open) = total(&conn);
    assert!((unread - readable).abs() < 0.01, "{unread} {readable}");
    assert_eq!(open, ["conv-good"]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_live_session_that_cannot_be_read_runs_in_the_usage_and_one_with_no_known_cli_is_left_out() {
    let mut conn = store::open(std::path::Path::new(":memory:")).unwrap();
    for id in ["bad-kind", "bad-cli", "bad-host"] {
        put(&mut conn, id, &format!("conv-{id}"), "working", 1);
    }
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET kind = 'unread' WHERE id = 'bad-kind'",
            [],
        )?;
        tx.exec(
            "UPDATE sessions SET cli = 'unread' WHERE id = 'bad-cli'",
            [],
        )?;
        tx.exec(
            "UPDATE sessions SET kind = 'mine', host = 'no/session' WHERE id = 'bad-host'",
            [],
        )
    })
    .unwrap();

    let passes = SessionUsage::passes(&conn).unwrap();
    let found: Vec<(&str, bool)> = passes
        .iter()
        .map(|pass| (pass.claude.as_str(), pass.live))
        .collect();
    assert_eq!(found, [("conv-bad-kind", true)]);
}

use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use prw_core::jira::adf;
use prw_core::jira::ticket::Comment;
use prw_core::ticketboard::MockTicketBoard;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_store::keep;
use prw_store::store::{self, Db};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::StoryDrawing;
use crate::read::Read;

static RUN: AtomicU32 = AtomicU32::new(0);

fn world() -> (StateDir, Db) {
    let dir = std::env::temp_dir().join(format!(
        "prw-drawing-{}-{}",
        std::process::id(),
        RUN.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(dir);
    fs::write(
        state_dir.config(),
        json!({"repos": [{"repo": "acme/shop", "name": "shop"}]}).to_string(),
    )
    .unwrap();
    let conn = store::open(&state_dir.db()).unwrap();
    (state_dir, conn)
}

fn lone(key: &str, mine: bool, category: &str) -> Value {
    json!({"key": key, "title": format!("Title of {key}"), "url": format!("https://j.test/browse/{key}"),
        "status": "In Progress", "category": category, "subtask": false, "mine": mine, "assignee": "Me"})
}

fn status_comment() -> Comment {
    let markdown = "## Status\n## Pull requests\n| Subtask | What | Pull request | State |\n|---|---|---|---|\n| ABC-12 | Adds it | [shop#7](https://github.com/acme/shop/pull/7) | Open |\n## Waiting on\n- Review of shop#7.\n## Not changed\nNothing.";
    Comment::from_rest(
        &json!({"id": "5", "created": "2026-11-16T09:00:00.000+0000",
        "author": {"accountId": "me-id", "displayName": "Me"}, "body": adf::to_adf(markdown)}),
    )
}

#[test]
fn the_preview_names_each_story_skipped_or_changed_and_writes_nothing() {
    let (state_dir, mut conn) = world();
    let mut data = json!({"site": "https://j.test", "meId": "me-id", "family": [],
        "rows": [lone("ABC-12", true, "indeterminate"), lone("ABC-20", true, "done"),
            json!({"key": "ABC-31", "title": "Sub", "url": "https://j.test/browse/ABC-31", "status": "Open",
                "category": "new", "subtask": true, "mine": true, "assignee": "Me",
                "parent": {"key": "ABC-30", "title": "A teammate's story"}})]});
    data["at"] = json!("2026-11-16T09:00:00Z");
    Read::keep(&mut conn, Arc::new(data.clone()));
    let picture = Picture {
        key: "shop#7".into(),
        mine: true,
        ticket: "ABC-12".parse().ok(),
        merged: true,
        closed: true,
        merged_at: "2026-11-16T08:00:00Z".into(),
        merge_commit: "6cb88fb0123456".parse().ok(),
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(
            PR,
            "shop#7",
            1_000_000,
            &serde_json::to_string(&picture).unwrap(),
        )
        .unwrap();
    let mut board = MockTicketBoard::new();
    board
        .expect_comments()
        .times(1)
        .returning(|_| Ok(vec![status_comment()]));
    let said = StoryDrawing {
        state_dir: &state_dir,
    }
    .preview(&conn, &board, &["all"])
    .unwrap();
    assert!(said.contains("ABC-12: changed"), "{said}");
    assert!(
        said.contains("  - [Waiting on] Review of shop#7."),
        "{said}"
    );
    assert!(
        said.contains("  + [Pull requests] ABC-12 | Adds it | shop#7 | Merged (6cb88fb)"),
        "{said}"
    );
    assert!(said.contains("ABC-20: skipped, done in Jira"), "{said}");
    assert!(
        said.contains("ABC-30: skipped, a teammate's story"),
        "{said}"
    );
    assert!(
        said.ends_with("0 unchanged, 1 changed, 2 skipped\n"),
        "{said}"
    );
}

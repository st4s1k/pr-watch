use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_store::door::{Call, Kept};
use prw_store::testhelp::TestDb;
use prw_store::{claimed, keep, store};
use prw_types::claim::{Claim, Holder};
use prw_types::statedir::StateDir;
use serde_json::json;
use std::sync::Arc;

use super::*;
use crate::flow::TABLE;
use crate::read::Read;
use crate::runparts::RunParts;
use prw_types::fresh_dir;

const T0: i64 = 1_762_074_000;

fn add_ticket(
    conn: &mut Db,
    reg: &Registry,
    key: &str,
    holder: Holder,
    prs: &[(&str, bool, &str)],
) {
    for (event, by) in [("read", "you"), ("plan", "session:p"), ("claimed", "you")] {
        Call {
            tbl: TABLE,
            key,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(conn, reg, T0)
        .unwrap();
    }
    let claim = Claim {
        holder,
        at: "2026-11-02T09:00:00Z".into(),
    };
    keep::Keep::on(conn)
        .note_put(claimed::NOTE, key, &claim.note().to_string())
        .unwrap();
    for (pr_key, mine, author) in prs {
        let picture = Picture {
            mine: *mine,
            author: (*author).into(),
            ticket: key.parse().ok(),
            ..Picture::default()
        };
        keep::Keep::on(conn)
            .put_picture(PR, pr_key, T0, &serde_json::to_string(&picture).unwrap())
            .unwrap();
    }
}

#[test]
fn own_done_ends_own_task_keeps_plain_and_notes_teammate_refusal_once() {
    let path = fresh_dir("prw-owndone-wire");
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);

    let data = json!({"rows": [
        {"key": "PRJ-1", "title": "Own", "mine": true, "category": "indeterminate", "components": []},
        {"key": "PRJ-2", "title": "Plain", "mine": true, "category": "indeterminate", "components": []},
        {"key": "PRJ-3", "title": "Teammate", "mine": true, "category": "indeterminate", "components": []},
    ]});
    Read::keep(&mut conn, Arc::new(data.clone()));
    add_ticket(
        &mut conn,
        &reg,
        "PRJ-1",
        Holder::Own {
            by: "session:p".into(),
            why: "walk".into(),
        },
        &[("orders#138", true, "me")],
    );
    add_ticket(
        &mut conn,
        &reg,
        "PRJ-2",
        Holder::Terminal,
        &[("orders#139", true, "me")],
    );
    add_ticket(
        &mut conn,
        &reg,
        "PRJ-3",
        Holder::Own {
            by: "session:p".into(),
            why: "walk".into(),
        },
        &[("orders#140", true, "me"), ("orders#40", false, "ana")],
    );

    let rows = crate::read::all(&data);
    let parts = RunParts::new();
    let run = parts.run(&dir, None);
    let own_done = OwnDone {
        run: &run,
        reg: &reg,
        rows: &rows,
        now: T0 + 300,
    };

    let lines = own_done.run(&mut conn);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("#138"), "{lines:?}");
    assert!(Claims::held(&conn, "PRJ-1").is_none());
    assert_eq!(
        Kept::read(&conn, TABLE, "PRJ-1").unwrap().unwrap().state,
        "pr"
    );
    assert!(Claims::held(&conn, "PRJ-2").is_some());
    assert!(Claims::own_task(&conn, "PRJ-3").is_some());
    assert!(keep::Keep::on(&conn)
        .note_get(REFUSED, "PRJ-3")
        .unwrap()
        .unwrap()
        .contains("PR #40 by ana"));
    assert_eq!(own_done.run(&mut conn), Vec::<String>::new());

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn an_own_task_with_an_open_pr_stays_claimed_while_the_pull_requests_cannot_be_read() {
    let path = fresh_dir("prw-owndone-unread");
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    let data = json!({"rows": [
        {"key": "PRJ-1", "title": "Own", "mine": true, "category": "indeterminate", "components": []},
    ]});
    Read::keep(&mut conn, Arc::new(data.clone()));
    let own = Holder::Own {
        by: "session:p".into(),
        why: "walk".into(),
    };
    add_ticket(&mut conn, &reg, "PRJ-1", own, &[("orders#138", true, "me")]);
    let rows = crate::read::all(&data);
    let parts = RunParts::new();
    let run = parts.run(&dir, None);
    let own_done = OwnDone {
        run: &run,
        reg: &reg,
        rows: &rows,
        now: T0 + 300,
    };

    TestDb::rename_table(&dir.db(), "pictures", "pictures_gone").unwrap();
    let (lines, logged) = log::captured(|| own_done.run(&mut conn));

    assert_eq!(lines, Vec::<String>::new());
    assert!(Claims::own_task(&conn, "PRJ-1").is_some());
    assert_eq!(
        logged,
        ["giving back your own tasks waits: the pull requests cannot be read: pr-watch.db: no such table: pictures"]
    );

    TestDb::rename_table(&dir.db(), "pictures_gone", "pictures").unwrap();
    assert_eq!(own_done.run(&mut conn).len(), 1);
    assert!(Claims::own_task(&conn, "PRJ-1").is_none());

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

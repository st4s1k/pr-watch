use std::time::Duration;

use prw_types::statedir::StateDir;
use serde_json::json;

use super::*;
use crate::store::Store;

fn temp_state(name: &str) -> (std::path::PathBuf, StateDir, Db) {
    let dir = std::env::temp_dir().join(format!("prw-asks-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = StateDir::new(&dir);
    let db = Store::open_app(&state).unwrap();
    (dir, state, db)
}

#[test]
fn ask_variants_roundtrip() {
    let variants = [
        (Ask::Status, "status"),
        (Ask::Shutdown, "shutdown"),
        (Ask::PowerOn, "power-on"),
        (Ask::Reopen, "reopen"),
        (Ask::ShowWindow, "show-window"),
        (Ask::Run, "run"),
        (Ask::Quit, "quit"),
    ];
    for (ask, word) in variants {
        assert_eq!(ask.as_str(), word);
        assert_eq!(Ask::parse(word), Some(ask));
    }
    assert_eq!(Ask::parse("unknown"), None);
}

#[test]
fn unknown_kind_is_logged_and_deleted() {
    let (dir, _state, db) = temp_state("unknown");
    db.write(|tx| {
        tx.exec(
            "INSERT INTO asks (kind, body, at) VALUES ('bogus', '{}', '2026-12-09T00:00:00Z')",
            [],
        )
    })
    .unwrap();
    let asks = Asks::on(&db);
    let id = asks
        .enqueue(Ask::Status, &json!({}), "2026-12-09T00:00:01Z")
        .unwrap();

    let rows = asks.list().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, id);
    assert_eq!(rows[0].kind, Ask::Status);

    let remaining: i64 = db
        .rx()
        .query_row(
            "SELECT COUNT(*) FROM asks WHERE kind = 'bogus'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(remaining, 0);
    drop(db);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn finish_ask_deletes_ask_and_writes_answer_in_one_transaction() {
    let (dir, state, db) = temp_state("finish");
    let cli = Store::open_cli(&state, crate::Role::TicketWorkflow).unwrap();
    let id = Asks::on(&cli)
        .enqueue(Ask::Run, &json!({"action": "run"}), "2026-12-09T00:00:00Z")
        .unwrap();

    Asks::on(&db)
        .finish_ask(
            id,
            true,
            &json!({"ok": true, "message": "started"}),
            "2026-12-09T00:00:01Z",
        )
        .unwrap();

    let ask_count: i64 = db
        .rx()
        .query_row("SELECT COUNT(*) FROM asks WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(ask_count, 0);

    let answer = Asks::on(&cli)
        .wait_answer(id, Duration::from_millis(50))
        .unwrap()
        .unwrap();
    assert_eq!(answer.id, id);
    assert!(answer.ok);
    assert_eq!(answer.body["message"], "started");
    assert_eq!(Asks::on(&cli).answer(id).unwrap(), None);

    drop(cli);
    drop(db);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sweep_answers_drops_older_rows() {
    let (dir, _state, db) = temp_state("sweep");
    let asks = Asks::on(&db);
    let old_id = asks
        .enqueue(Ask::Status, &json!({}), "2026-12-09T00:00:00Z")
        .unwrap();
    let new_id = asks
        .enqueue(Ask::Status, &json!({}), "2026-12-09T00:05:00Z")
        .unwrap();
    asks.finish_ask(old_id, true, &json!({}), "2026-12-09T00:00:01Z")
        .unwrap();
    asks.finish_ask(new_id, true, &json!({}), "2026-12-09T00:05:01Z")
        .unwrap();

    let deleted = asks.sweep_answers("2026-12-09T00:03:00Z").unwrap();
    assert_eq!(deleted, 1);
    assert_eq!(asks.answer(old_id).unwrap(), None);
    assert!(asks.answer(new_id).unwrap().is_some());

    drop(db);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_new_ask_never_reads_the_answer_an_older_ask_left() {
    let (dir, _state, db) = temp_state("left-answer");
    let asks = Asks::on(&db);
    let status = asks
        .enqueue(Ask::Status, &json!({}), "2026-12-09T00:00:00Z")
        .unwrap();
    asks.finish_ask(
        status,
        true,
        &json!({"said": "status"}),
        "2026-12-09T00:00:01Z",
    )
    .unwrap();

    let shutdown = asks
        .enqueue(Ask::Shutdown, &json!({}), "2026-12-09T00:00:02Z")
        .unwrap();

    assert_ne!(shutdown, status);
    assert_eq!(asks.answer(shutdown).unwrap(), None);

    drop(db);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_ask_given_up_is_taken_back_so_it_never_runs_late() {
    let (dir, _state, db) = temp_state("given-up");
    let asks = Asks::on(&db);
    let id = asks
        .enqueue(Ask::Shutdown, &json!({}), "2026-12-09T00:00:00Z")
        .unwrap();

    assert_eq!(asks.wait_answer(id, Duration::ZERO).unwrap(), None);

    assert_eq!(asks.list().unwrap(), Vec::<AskRow>::new());

    drop(db);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn asks_made_before_a_start_are_dropped_and_later_ones_kept() {
    let (dir, _state, db) = temp_state("before-start");
    let asks = Asks::on(&db);
    asks.enqueue(Ask::Quit, &json!({}), "2026-12-09T00:00:00Z")
        .unwrap();
    let later = asks
        .enqueue(Ask::Status, &json!({}), "2026-12-09T00:05:00Z")
        .unwrap();

    assert_eq!(asks.drop_asks_before("2026-12-09T00:05:00Z").unwrap(), 1);

    let left: Vec<i64> = asks.list().unwrap().iter().map(|row| row.id).collect();
    assert_eq!(left, vec![later]);

    drop(db);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_ask_finished_twice_leaves_no_second_answer() {
    let (dir, state, db) = temp_state("twice");
    let cli = Store::open_cli(&state, crate::Role::TicketWorkflow).unwrap();
    let id = Asks::on(&cli)
        .enqueue(Ask::Status, &json!({}), "2026-12-09T00:00:00Z")
        .unwrap();
    let asks = Asks::on(&db);
    asks.finish_ask(id, true, &json!({}), "2026-12-09T00:00:01Z")
        .unwrap();
    assert!(Asks::on(&cli).take_answer(id).unwrap().is_some());

    asks.finish_ask(id, true, &json!({}), "2026-12-09T00:00:02Z")
        .unwrap();
    assert_eq!(asks.answer(id).unwrap(), None);
    drop((cli, db));
    let _ = std::fs::remove_dir_all(dir);
}

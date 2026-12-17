use super::*;
use crate::record::Record;
use prw_core::sessions::MockSessions;
use prw_store::store;
use prw_types::SessionId;
use serde_json::json;
use std::sync::{Arc, Mutex};

fn state_dir(name: &str) -> StateDir {
    let dir = std::env::temp_dir().join(format!("prw-rogue-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    StateDir::new(&dir)
}

fn record(state_dir: &StateDir, id: &str, ended: bool) {
    let mut conn = store::open(&state_dir.db()).unwrap();
    let sid: SessionId = id.parse().unwrap();
    let record = Record {
        host: Some(sid.clone()),
        ..Record::new(sid.clone())
    };
    Record::claim(&mut conn, &record, false).unwrap();
    let state = if ended {
        crate::Session::Ended
    } else {
        crate::Session::Working
    };
    Record::set_state(&mut conn, &sid, state).unwrap();
}

fn hosts(
    attached: &'static [&'static str],
    others: &'static [&'static str],
) -> (MockSessions, Arc<Mutex<Vec<String>>>) {
    let ended = Arc::new(Mutex::new(Vec::new()));
    let told = Arc::clone(&ended);
    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(move || {
        others
            .iter()
            .map(|id| json!({"id": id, "attached": false}))
            .chain(
                attached
                    .iter()
                    .map(|id| json!({"id": id, "attached": true})),
            )
            .collect()
    });
    sessions.expect_end().returning(move |id| {
        told.lock().unwrap().push(id.to_string());
        Ok(())
    });
    (sessions, ended)
}

#[test]
fn a_host_whose_record_ended_is_ended_at_start() {
    let dir = state_dir("ended");
    record(&dir, "chat-old", true);
    let (sessions, ended) = hosts(&[], &["chat-old"]);

    Rogue::end_leftovers(&dir, &sessions);

    assert_eq!(*ended.lock().unwrap(), ["chat-old"]);
}

#[test]
fn a_host_with_no_record_is_ended_at_start() {
    let dir = state_dir("none");
    let (sessions, ended) = hosts(&[], &["stray-1"]);

    Rogue::end_leftovers(&dir, &sessions);

    assert_eq!(*ended.lock().unwrap(), ["stray-1"]);
}

#[test]
fn a_host_with_a_live_record_stays() {
    let dir = state_dir("live");
    record(&dir, "chat-live", false);
    let (sessions, ended) = hosts(&[], &["chat-live"]);

    Rogue::end_leftovers(&dir, &sessions);

    assert_eq!(*ended.lock().unwrap(), Vec::<String>::new());
}

#[test]
fn a_host_someone_has_open_stays_even_without_a_live_record() {
    let dir = state_dir("attached");
    record(&dir, "chat-open", true);
    let (sessions, ended) = hosts(&["chat-open"], &[]);

    Rogue::end_leftovers(&dir, &sessions);

    assert_eq!(*ended.lock().unwrap(), Vec::<String>::new());
}

#[test]
fn records_that_cannot_be_read_end_no_host() {
    let dir = state_dir("unreadable");
    std::fs::write(dir.db(), b"this is not a database, only text").unwrap();
    let (sessions, ended) = hosts(&[], &["stray-1"]);

    Rogue::end_leftovers(&dir, &sessions);

    assert_eq!(*ended.lock().unwrap(), Vec::<String>::new());
}

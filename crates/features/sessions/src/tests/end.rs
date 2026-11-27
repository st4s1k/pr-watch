use super::*;
use crate::trust::Trust;
use prw_core::store;
use serde_json::json;
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

static RUN: AtomicU32 = AtomicU32::new(0);

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "prw-sess-end-{}-{}-{}",
            std::process::id(),
            RUN.fetch_add(1, Ordering::SeqCst),
            name
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct FakeHost {
    running: RefCell<bool>,
    lines: RefCell<Vec<String>>,
    trusted: RefCell<Vec<PathBuf>>,
    pressed: RefCell<Vec<Vec<u8>>>,
    ended: RefCell<usize>,
    restarted: RefCell<usize>,
    restart_ok: bool,
}

impl FakeHost {
    fn new(lines: &[&str]) -> Self {
        Self {
            running: RefCell::new(true),
            lines: RefCell::new(lines.iter().map(|s| (*s).to_string()).collect()),
            trusted: RefCell::new(Vec::new()),
            pressed: RefCell::new(Vec::new()),
            ended: RefCell::new(0),
            restarted: RefCell::new(0),
            restart_ok: true,
        }
    }
}

impl Host for FakeHost {
    fn info(&self, host: &str) -> Result<serde_json::Value, ClientError> {
        if *self.running.borrow() {
            Ok(json!({"id": host, "attached": false}))
        } else {
            Err(ClientError::NotRunning(host.to_string()))
        }
    }

    fn screen(&self, _host: &str) -> Result<serde_json::Value, ClientError> {
        Ok(json!({"lines": *self.lines.borrow()}))
    }

    fn press(&self, _host: &str, keys: &[u8]) -> Result<(), ClientError> {
        self.pressed.borrow_mut().push(keys.to_vec());
        Ok(())
    }

    fn end(&self, _host: &str) {
        *self.ended.borrow_mut() += 1;
        *self.running.borrow_mut() = false;
    }

    fn wait_gone(&self, _host: &str, _limit: Duration) {}

    fn trust(&self, folder: &Path) {
        self.trusted.borrow_mut().push(folder.to_path_buf());
    }

    fn restart(&self, _id: &str) -> Result<(), Error> {
        *self.restarted.borrow_mut() += 1;
        if self.restart_ok {
            *self.running.borrow_mut() = true;
            Ok(())
        } else {
            Err(Error::NoSession("boom".into()))
        }
    }
}

fn insert_starting(conn: &mut Connection, id: &str, folder: &Path, began: i64) {
    let record = Record {
        id: id.into(),
        kind: prw_core::session::Kind::Review,
        pr: "orders#167".into(),
        host: id.into(),
        folder: folder.display().to_string(),
        since: began,
        began,
        state: "starting".into(),
        ..Record::default()
    };
    Record::claim(conn, &record, false).unwrap();
}

const TRUST_SCREEN: [&str; 4] = [
    "Accessing workspace /tmp/job",
    "Quick safety check: Is this a project you created or one you trust?",
    "❯ 1. No, exit",
    "  2. Yes, I trust this folder",
];

#[test]
fn answer_keys_reads_option_positions_from_screen() {
    let normal: Vec<String> = TRUST_SCREEN.iter().map(|s| (*s).to_string()).collect();
    assert_eq!(Trust::answer_keys(&normal), Some(b"\x1b[B\r".to_vec()));

    let yes_first = [
        "Is this a project you created or one you trust?".to_string(),
        "❯ Yes, I trust this folder".to_string(),
        "  No, exit".to_string(),
    ];
    assert_eq!(Trust::answer_keys(&yes_first), Some(b"\r".to_vec()));

    let no_second_selected = [
        "Is this a project you created or one you trust?".to_string(),
        "  Yes, I trust this folder".to_string(),
        "❯ No, exit".to_string(),
    ];
    assert_eq!(
        Trust::answer_keys(&no_second_selected),
        Some(b"\x1b[A\r".to_vec())
    );
}

#[test]
fn reap_answers_trust_question_writes_trust_and_keeps_session_open() {
    let dir = Dir::new("answer");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let job_dir = dir.0.join("orders-167-review");
    let began = 1_000_000;
    insert_starting(&mut conn, "orders-167-review", &job_dir, began);
    std::env::set_var("PRW_NOW", (began + 100).to_string());

    let host = FakeHost::new(&TRUST_SCREEN);
    End::of(&state_dir).reap_with(&mut conn, &host).unwrap();

    assert_eq!(host.trusted.borrow().as_slice(), &[job_dir]);
    assert_eq!(host.pressed.borrow().as_slice(), &[b"\x1b[B\r".to_vec()]);
    assert_eq!(*host.ended.borrow(), 0);
    assert_eq!(
        Record::get(&conn, "orders-167-review")
            .unwrap()
            .unwrap()
            .state,
        "starting"
    );
}

#[test]
fn reap_restarts_once_when_trust_question_stays_then_closes_at_limit() {
    let dir = Dir::new("restart");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let job_dir = dir.0.join("orders-167-review");
    let began = 1_000_000;
    insert_starting(&mut conn, "orders-167-review", &job_dir, began);

    let host = FakeHost::new(&TRUST_SCREEN);
    std::env::set_var("PRW_NOW", (began + 60).to_string());
    End::of(&state_dir).reap_with(&mut conn, &host).unwrap();
    assert_eq!(host.pressed.borrow().len(), 1);
    assert_eq!(*host.restarted.borrow(), 0);

    std::env::set_var("PRW_NOW", (began + 120).to_string());
    End::of(&state_dir).reap_with(&mut conn, &host).unwrap();
    assert_eq!(host.pressed.borrow().len(), 1);
    assert_eq!(*host.restarted.borrow(), 1);
    assert_eq!(
        Record::get(&conn, "orders-167-review")
            .unwrap()
            .unwrap()
            .state,
        "starting"
    );

    std::env::set_var("PRW_NOW", (began + 601).to_string());
    End::of(&state_dir).reap_with(&mut conn, &host).unwrap();
    assert_eq!(*host.restarted.borrow(), 1);
    assert_eq!(
        Record::get(&conn, "orders-167-review")
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
}

#[test]
fn reap_closes_starting_session_without_trust_question_at_limit() {
    let dir = Dir::new("plain");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let job_dir = dir.0.join("orders-167-review");
    let began = 1_000_000;
    insert_starting(&mut conn, "orders-167-review", &job_dir, began);

    let host = FakeHost::new(&["Claude Code v1", "Loading..."]);
    std::env::set_var("PRW_NOW", (began + 601).to_string());
    End::of(&state_dir).reap_with(&mut conn, &host).unwrap();

    assert!(host.trusted.borrow().is_empty());
    assert!(host.pressed.borrow().is_empty());
    assert_eq!(*host.ended.borrow(), 1);
    assert_eq!(
        Record::get(&conn, "orders-167-review")
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
}

use super::*;
use crate::testhelp::TestSessions;
use crate::trust::Trust;
use crate::worked::Worked;
use prw_store::store::{self, AsRx};
use serde_json::json;
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use mockall::predicate::eq;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;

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
        let yours = path.join("your-docker");
        std::fs::create_dir_all(&yours).unwrap();
        std::fs::write(yours.join("config.json"), "{}").unwrap();
        std::env::set_var("DOCKER_CONFIG", &yours);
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
    live_ids: RefCell<std::collections::HashSet<SessionId>>,
    stays_alive: bool,
    lines: RefCell<Vec<String>>,
    trusted: RefCell<Vec<PathBuf>>,
    pressed: RefCell<Vec<Vec<u8>>>,
    ended: RefCell<usize>,
    restarted: RefCell<usize>,
    restarted_calls: RefCell<Vec<(SessionId, String)>>,
    opened: RefCell<usize>,
    up_since: i64,
    restart_ok: bool,
    claim_on_restart: bool,
    db: Option<PathBuf>,
}

impl FakeHost {
    fn new(lines: &[&str]) -> Self {
        Self {
            running: RefCell::new(true),
            live_ids: RefCell::new(std::collections::HashSet::new()),
            stays_alive: false,
            lines: RefCell::new(lines.iter().map(|s| (*s).to_string()).collect()),
            trusted: RefCell::new(Vec::new()),
            pressed: RefCell::new(Vec::new()),
            ended: RefCell::new(0),
            restarted: RefCell::new(0),
            restarted_calls: RefCell::new(Vec::new()),
            restart_ok: true,
            claim_on_restart: false,
            opened: RefCell::new(0),
            up_since: 0,
            db: None,
        }
    }

    fn with_db(mut self, db: PathBuf) -> Self {
        self.db = Some(db);
        self
    }

    fn gone(db: PathBuf) -> Self {
        let host = Self::new(&[]).with_db(db);
        *host.running.borrow_mut() = false;
        Self {
            claim_on_restart: true,
            ..host
        }
    }
}

impl Host for FakeHost {
    fn info(&self, host: &prw_types::SessionId) -> Result<serde_json::Value, ClientError> {
        if *self.running.borrow() || self.live_ids.borrow().contains(host) {
            Ok(json!({
                "id": host.as_str(),
                "attached": false,
                "since": prw_types::clock::stamp(self.up_since),
            }))
        } else {
            Err(ClientError::NotRunning(host.to_string()))
        }
    }

    fn screen(&self, _host: &prw_types::SessionId) -> Result<serde_json::Value, ClientError> {
        Ok(json!({"lines": *self.lines.borrow()}))
    }

    fn press(&self, _host: &prw_types::SessionId, keys: &[u8]) -> Result<(), ClientError> {
        self.pressed.borrow_mut().push(keys.to_vec());
        Ok(())
    }

    fn end(&self, _host: &prw_types::SessionId) {
        *self.ended.borrow_mut() += 1;
        if !self.stays_alive {
            *self.running.borrow_mut() = false;
        }
    }

    fn wait_gone(&self, _host: &prw_types::SessionId, _limit: Duration) -> Life {
        if *self.running.borrow() {
            Life::There
        } else {
            Life::Gone
        }
    }

    fn trust(&self, folder: &Path) {
        self.trusted.borrow_mut().push(folder.to_path_buf());
    }

    fn open(&self, _session: &Record) -> Result<(), ClientError> {
        *self.opened.borrow_mut() += 1;
        Ok(())
    }

    fn restart(&self, id: &prw_types::SessionId, input: &str) -> Result<(), Error> {
        *self.restarted.borrow_mut() += 1;
        self.restarted_calls
            .borrow_mut()
            .push((id.clone(), input.to_string()));
        if self.restart_ok {
            if self.claim_on_restart {
                self.live_ids.borrow_mut().insert(id.clone());
                if let Some(ref db) = self.db {
                    let mut conn = store::open(db)?;
                    let _ = Record::restart(&mut conn, id, clock::now())?;
                }
            } else {
                *self.running.borrow_mut() = true;
                if let Some(ref db) = self.db {
                    let mut conn = store::open(db)?;
                    Record::set_state(&mut conn, id, Session::Starting)?;
                }
            }
            Ok(())
        } else {
            Err(Error::NoSession("boom".into()))
        }
    }
}

fn sid(id: &str) -> prw_types::SessionId {
    id.parse().unwrap()
}

fn insert_starting(conn: &mut Db, id: &str, folder: &Path, began: i64) {
    let record = Record {
        kind: prw_core::session::Kind::Review,
        pr: "orders#167".into(),
        host: Some(sid(id)),
        folder: folder.display().to_string(),
        since: began,
        began,
        state: "starting".into(),
        ..Record::new(sid(id))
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
    std::env::set_var("PRW_NOW", prw_types::clock::stamp(began + 100));

    let host = FakeHost::new(&TRUST_SCREEN).with_db(state_dir.db());
    End::of(&state_dir, &quiet_sessions(), &quiet_docker())
        .reap_with(&mut conn, &host)
        .unwrap();

    assert_eq!(host.trusted.borrow().as_slice(), &[job_dir]);
    assert_eq!(host.pressed.borrow().as_slice(), &[b"\x1b[B\r".to_vec()]);
    assert_eq!(*host.ended.borrow(), 0);
    assert_eq!(
        Record::get(&conn, &sid("orders-167-review"))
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

    let host = FakeHost::new(&TRUST_SCREEN).with_db(state_dir.db());
    std::env::set_var("PRW_NOW", prw_types::clock::stamp(began + 60));
    End::of(&state_dir, &quiet_sessions(), &quiet_docker())
        .reap_with(&mut conn, &host)
        .unwrap();
    assert_eq!(host.pressed.borrow().len(), 1);
    assert_eq!(*host.restarted.borrow(), 0);

    std::env::set_var("PRW_NOW", prw_types::clock::stamp(began + 120));
    End::of(&state_dir, &quiet_sessions(), &quiet_docker())
        .reap_with(&mut conn, &host)
        .unwrap();
    assert_eq!(host.pressed.borrow().len(), 1);
    assert_eq!(*host.restarted.borrow(), 1);
    assert_eq!(
        Record::get(&conn, &sid("orders-167-review"))
            .unwrap()
            .unwrap()
            .state,
        "starting"
    );

    std::env::set_var("PRW_NOW", prw_types::clock::stamp(began + 601));
    End::of(&state_dir, &quiet_sessions(), &quiet_docker())
        .reap_with(&mut conn, &host)
        .unwrap();
    assert_eq!(*host.restarted.borrow(), 1);
    assert_eq!(
        Record::get(&conn, &sid("orders-167-review"))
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
    std::env::set_var("PRW_NOW", prw_types::clock::stamp(began + 601));
    End::of(&state_dir, &quiet_sessions(), &quiet_docker())
        .reap_with(&mut conn, &host)
        .unwrap();

    assert!(host.trusted.borrow().is_empty());
    assert!(host.pressed.borrow().is_empty());
    assert_eq!(*host.ended.borrow(), 1);
    let ended = Record::get(&conn, &sid("orders-167-review"))
        .unwrap()
        .unwrap();
    assert_eq!(ended.state, "ended");
    assert_eq!(ended.ended_why, "starting too long");
}

#[test]
fn a_reaped_idle_session_keeps_idle_too_long_as_its_reason() {
    let dir = Dir::new("idle-why");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let began = 1_000_000;
    let rec = Record {
        kind: prw_core::session::Kind::Plan,
        key: crate::sessionkey::SessionKey::parse("T-20-plan"),
        job: "plan".into(),
        host: Some(sid("T-20-plan")),
        since: began,
        began,
        state: "idle".into(),
        folder: dir.0.display().to_string(),
        ..Record::new(sid("T-20-plan"))
    };
    Record::claim(&mut conn, &rec, false).unwrap();
    conn.write(|tx| tx.exec("UPDATE sessions SET state = 'idle'", []))
        .unwrap();

    std::env::set_var("PRW_NOW", prw_types::clock::stamp(began + 100_000));
    End::of(&state_dir, &quiet_sessions(), &quiet_docker())
        .reap_with(&mut conn, &FakeHost::new(&[]))
        .unwrap();

    let ended = Record::get(&conn, &sid("T-20-plan")).unwrap().unwrap();
    assert_eq!(ended.state, "ended");
    assert_eq!(ended.ended_why, "idle too long");
}

#[test]
fn a_session_that_cannot_be_read_stays_while_its_program_runs_and_the_others_are_reaped() {
    let dir = Dir::new("reap-unread");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let began = 1_000_000;
    let rec = Record {
        kind: prw_core::session::Kind::Plan,
        key: crate::sessionkey::SessionKey::parse("T-20-plan"),
        job: "plan".into(),
        host: Some(sid("T-20-plan")),
        since: began,
        began,
        state: "idle".into(),
        ..Record::new(sid("T-20-plan"))
    };
    Record::claim(&mut conn, &rec, false).unwrap();
    conn.write(|tx| {
        tx.exec("UPDATE sessions SET state = 'idle'", [])?;
        tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state)
             VALUES ('orders-302-review', 'unread', '', 'orders#302', '', 'orders-302-review', '', 1, 'idle')",
            [],
        )
    })
    .unwrap();

    std::env::set_var("PRW_NOW", prw_types::clock::stamp(began + 100_000));
    let host = FakeHost::new(&[]);
    End::of(&state_dir, &quiet_sessions(), &quiet_docker())
        .reap_with(&mut conn, &host)
        .unwrap();

    let ended = Record::get(&conn, &sid("T-20-plan")).unwrap().unwrap();
    assert_eq!(ended.state, "ended");
    assert_eq!(*host.ended.borrow(), 1);
    let live = Record::live_rows(&conn).unwrap();
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].as_ref().unwrap_err().id, "orders-302-review");
}

const DAMAGED: &str = "fix-shop-9";
const BEGAN: i64 = 1_000_000;

struct Damaged {
    dir: Dir,
    conn: Db,
}

impl Damaged {
    fn new(name: &str, state: &str) -> Self {
        let dir = Dir::new(name);
        let conn = store::open(&StateDir::new(&dir.0).db()).unwrap();
        let mut made = Self { dir, conn };
        TestSessions::damaged_running(&mut made.conn, &sid(DAMAGED)).unwrap();
        made.set("state", &format!("'{state}'"));
        made.set("began", &BEGAN.to_string());
        made
    }

    fn set(&self, column: &str, value: &str) {
        self.conn
            .write(|tx| {
                tx.exec(
                    &format!("UPDATE sessions SET {column} = {value} WHERE id = ?1"),
                    [DAMAGED],
                )
            })
            .unwrap();
    }

    fn state(&self) -> String {
        self.conn
            .as_rx()
            .query_opt(
                "SELECT state FROM sessions WHERE id = ?1",
                [DAMAGED],
                |row| row.get(0),
            )
            .unwrap()
            .unwrap()
    }

    fn reap(&mut self, host: &FakeHost, now: i64) -> Vec<String> {
        let state_dir = StateDir::new(&self.dir.0);
        let ((), said) = log::captured(|| reap_at(&state_dir, &mut self.conn, host, now));
        said.into_iter()
            .filter(|line| line.contains(DAMAGED))
            .collect()
    }

    fn gone_host(&self) -> FakeHost {
        FakeHost::gone(StateDir::new(&self.dir.0).db())
    }
}

#[test]
fn a_session_that_cannot_be_read_is_ended_once_its_program_is_gone() {
    let mut world = Damaged::new("unread-gone", "working");
    let asking = |conn: &Db| {
        keep::Keep::on(conn)
            .note_get(crate::event::ASKING, DAMAGED)
            .unwrap()
    };
    keep::Keep::on(&world.conn)
        .note_put(crate::event::ASKING, DAMAGED, "Which one?")
        .unwrap();
    assert!(Record::live(&world.conn).is_err());
    let host = world.gone_host();

    let said = world.reap(&host, BEGAN + 100_000);

    assert_eq!(world.state(), "ended");
    assert_eq!(Record::live(&world.conn).unwrap(), Vec::new());
    assert_eq!(asking(&world.conn), None);
    assert_eq!(*host.restarted.borrow(), 0, "what it did cannot be read");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("shop#9: its session fix-shop-9 could not be read: ")
            && said[0].contains("unread")
            && said[0].ends_with("; its program is gone, so it is closed"),
        "{said:?}"
    );
    assert_eq!(world.reap(&host, BEGAN + 100_060), Vec::<String>::new());
}

#[test]
fn a_session_that_cannot_be_read_and_has_no_host_is_ended() {
    let mut world = Damaged::new("unread-no-host", "working");
    world.set("host", "''");

    world.reap(&FakeHost::new(&[]), BEGAN + 100_000);

    assert_eq!(world.state(), "ended");
}

#[test]
fn a_session_that_cannot_be_read_stays_while_its_program_runs_and_is_logged_once() {
    let mut world = Damaged::new("unread-runs", "working");
    let host = FakeHost::new(&[]);

    let mut said = world.reap(&host, BEGAN + 100_000);
    said.extend(world.reap(&host, BEGAN + 100_060));

    assert_eq!(world.state(), "working");
    assert!(Record::live(&world.conn).is_err());
    assert_eq!(*host.ended.borrow(), 0);
    assert_eq!(said.len(), 1, "told once: {said:?}");
}

#[test]
fn a_session_whose_host_cannot_be_read_stays() {
    let mut world = Damaged::new("unread-host", "working");
    let host = world.gone_host();

    for damage in ["x'ff'", "'../no host'"] {
        world.set("host", damage);
        world.reap(&host, BEGAN + 100_000);
        assert_eq!(world.state(), "working", "{damage}");
    }
}

#[test]
fn a_damaged_session_that_may_still_be_starting_is_left_until_its_time_to_start_is_over() {
    let mut world = Damaged::new("unread-starting", "starting");
    let host = world.gone_host();

    world.reap(&host, BEGAN);
    assert_eq!(world.state(), "starting");

    world.reap(&host, BEGAN + 100_000);
    assert_eq!(world.state(), "ended");

    world.set("state", "x'ff'");
    world.reap(&host, BEGAN);
    assert!(
        Record::live(&world.conn).is_err(),
        "a state that cannot be read may be a start"
    );
    world.reap(&host, BEGAN + 100_000);
    assert_eq!(world.state(), "ended");
}

#[test]
fn a_damaged_session_is_reaped_beside_a_good_one() {
    let mut world = Damaged::new("unread-beside", "working");
    let good = Record {
        kind: prw_core::session::Kind::Plan,
        key: crate::sessionkey::SessionKey::parse("T-20-plan"),
        since: BEGAN,
        ..Record::new(sid("T-20-plan"))
    };
    Record::claim(&mut world.conn, &good, false).unwrap();
    let host = world.gone_host();

    world.reap(&host, BEGAN + 100_000);

    assert_eq!(world.state(), "ended");
    let calls = host.restarted_calls.borrow();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0].0, sid("T-20-plan"));
}

#[test]
fn a_starting_agy_session_whose_transcript_moves_is_not_reaped() {
    let dir = Dir::new("agy-moves");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let home = dir.0.join("home");
    std::env::set_var("HOME", &home);
    let now = prw_types::clock::now() + 60;
    let began = now - 11 * 60;
    let conversation: prw_types::ConversationId = "conv-agy-moves".parse().unwrap();
    let rec = Record {
        kind: prw_core::session::Kind::Chat,
        key: crate::sessionkey::SessionKey::parse("chat-9"),
        job: "chat".into(),
        host: Some(sid("chat-9")),
        conversation: Some(conversation.clone()),
        since: began,
        began,
        state: "starting".into(),
        folder: dir.0.display().to_string(),
        cli: prw_core::cli::Cli::Agy,
        ..Record::new(sid("chat-9"))
    };
    Record::claim(&mut conn, &rec, false).unwrap();
    let logs = home
        .join(".gemini/antigravity-cli/brain")
        .join(conversation.as_str())
        .join(".system_generated/logs");
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::write(logs.join("transcript_full.jsonl"), "{}\n").unwrap();

    let host = FakeHost::new(&[]);
    std::env::set_var("PRW_NOW", prw_types::clock::stamp(now));
    End::of(&state_dir, &quiet_sessions(), &quiet_docker())
        .reap_with(&mut conn, &host)
        .unwrap();

    assert_eq!(
        Record::get(&conn, &sid("chat-9")).unwrap().unwrap().state,
        "starting"
    );
    assert_eq!(*host.ended.borrow(), 0);
}

fn quiet_sessions() -> MockSessions {
    MockSessions::new()
}

fn quiet_docker() -> MockPrograms {
    let mut programs = MockPrograms::new();
    programs
        .expect_docker_prune()
        .returning(|_| Err(prw_core::process::Failed::Said("no docker".into())));
    programs
}

#[test]
fn a_closed_session_is_ended_once_and_its_unnamed_images_are_pruned() {
    let dir = Dir::new("close");
    let state_dir = StateDir::new(&dir.0);
    let own = (
        "DOCKER_CONFIG".to_string(),
        state_dir.join("docker").display().to_string(),
    );
    let mut conn = store::open(&state_dir.db()).unwrap();
    insert_starting(&mut conn, "orders-167-review", &dir.0, 1_000_000);
    let session = Record::get(&conn, &"orders-167-review".parse().unwrap())
        .unwrap()
        .unwrap();
    let mut sessions = MockSessions::new();
    let sid: prw_types::SessionId = "orders-167-review".parse().unwrap();
    sessions
        .expect_end()
        .with(eq(sid.clone()))
        .times(1)
        .returning(|_| Ok(()));
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    let mut programs = MockPrograms::new();
    programs
        .expect_docker_prune()
        .withf(move |env| env.contains(&own))
        .times(1)
        .returning(|_| Ok("deleted: sha256:a\nTotal reclaimed space: 1.2GB\n".into()));

    let ((), said) = prw_core::log::captured(|| {
        End::of(&state_dir, &sessions, &programs)
            .close(&mut conn, &session)
            .unwrap();
    });

    assert_eq!(Record::get(&conn, &sid).unwrap().unwrap().state, "ended");
    assert_eq!(said, ["docker: removed 1 unnamed images, 1.2GB freed"]);
}

#[test]
fn a_session_start_and_end_write_one_span_each() {
    let dir = Dir::new("spans");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    insert_starting(&mut conn, "orders-167-review", &dir.0, 1_000_000);
    let session = Record::get(&conn, &"orders-167-review".parse().unwrap())
        .unwrap()
        .unwrap();
    let mut sessions = MockSessions::new();
    sessions.expect_end().returning(|_| Ok(()));
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    let (closed, lines) = prw_core::spans::Spans::caught(&state_dir, || {
        End::of(&state_dir, &sessions, &quiet_docker()).close(&mut conn, &session)
    });
    closed.unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["span"], "session.end");
}

#[test]
fn a_prune_that_fails_ends_the_session_all_the_same_and_says_nothing() {
    let dir = Dir::new("noprune");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    insert_starting(&mut conn, "orders-167-review", &dir.0, 1_000_000);
    let session = Record::get(&conn, &sid("orders-167-review"))
        .unwrap()
        .unwrap();
    let mut sessions = MockSessions::new();
    sessions.expect_end().times(1).returning(|_| Ok(()));
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));

    let ((), said) = prw_core::log::captured(|| {
        End::of(&state_dir, &sessions, &quiet_docker())
            .close(&mut conn, &session)
            .unwrap();
    });

    assert!(said.is_empty(), "{said:?}");
    assert_eq!(
        Record::get(&conn, &sid("orders-167-review"))
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
}

#[test]
fn an_agy_session_whose_window_closed_is_started_once_then_ended() {
    let dir = Dir::new("agy-gone");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let began = 1_000_000;
    let rec = Record {
        kind: prw_core::session::Kind::Review,
        pr: "orders#168".into(),
        job: "review".into(),
        host: Some(sid("orders-168-review")),
        conversation: "conv-agy".parse().ok(),
        since: began,
        began,
        state: "working".into(),
        folder: dir.0.display().to_string(),
        cli: prw_core::cli::Cli::Agy,
        ..Record::new(sid("orders-168-review"))
    };
    Record::claim(&mut conn, &rec, false).unwrap();

    let host = FakeHost::gone(state_dir.db());
    reap_at(&state_dir, &mut conn, &host, began + 100);
    let first = Record::get(&conn, &sid("orders-168-review"))
        .unwrap()
        .unwrap();
    assert_eq!(first.state, "starting");
    assert!(first.restarted);
    assert_eq!(
        host.restarted_calls.borrow().as_slice(),
        &[(sid("orders-168-review"), crate::record::GO_ON.to_string())]
    );

    host.live_ids.borrow_mut().clear();
    reap_at(&state_dir, &mut conn, &host, began + 200);
    let second = Record::get(&conn, &sid("orders-168-review"))
        .unwrap()
        .unwrap();
    assert_eq!(second.state, "ended");
    assert_eq!(*host.restarted.borrow(), 1);
}

#[test]
fn closing_or_reaping_a_session_clears_its_asking_note() {
    let dir = Dir::new("clear-asking");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let began = 1_000_000;
    let put_agy = |conn: &mut Db, id: &str| {
        let rec = Record {
            kind: prw_core::session::Kind::Plan,
            key: crate::sessionkey::SessionKey::parse(id),
            job: "plan".into(),
            host: Some(sid(id)),
            conversation: "conv-agy".parse().ok(),
            since: began,
            began,
            state: "working".into(),
            folder: dir.0.display().to_string(),
            cli: prw_core::cli::Cli::Agy,
            ..Record::new(sid(id))
        };
        Record::claim(conn, &rec, false).unwrap();
        keep::Keep::on(conn)
            .note_put(crate::event::ASKING, id, r#"{"id":"q-1"}"#)
            .unwrap();
        Record::get(conn, &sid(id)).unwrap().unwrap()
    };

    let closed = put_agy(&mut conn, "T-10-plan");
    let mut sessions = MockSessions::new();
    sessions.expect_end().returning(|_| Ok(()));
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    End::of(&state_dir, &sessions, &quiet_docker())
        .close(&mut conn, &closed)
        .unwrap();
    assert!(keep::Keep::on(&conn)
        .note_get(crate::event::ASKING, "T-10-plan")
        .unwrap()
        .is_none());

    put_agy(&mut conn, "T-11-plan");
    let host_gone = FakeHost::gone(state_dir.db());
    reap_at(&state_dir, &mut conn, &host_gone, began + 100);
    assert!(keep::Keep::on(&conn)
        .note_get(crate::event::ASKING, "T-11-plan")
        .unwrap()
        .is_none());
    assert_eq!(
        Record::get(&conn, &sid("T-11-plan"))
            .unwrap()
            .unwrap()
            .state,
        "starting"
    );
    keep::Keep::on(&conn)
        .note_put(crate::event::ASKING, "T-11-plan", r#"{"id":"q-2"}"#)
        .unwrap();
    host_gone.live_ids.borrow_mut().clear();
    reap_at(&state_dir, &mut conn, &host_gone, began + 200);
    assert!(keep::Keep::on(&conn)
        .note_get(crate::event::ASKING, "T-11-plan")
        .unwrap()
        .is_none());
    assert_eq!(
        Record::get(&conn, &sid("T-11-plan"))
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );

    put_agy(&mut conn, "T-12-plan");
    let host_live = FakeHost::new(&[]);
    std::env::set_var("PRW_NOW", prw_types::clock::stamp(began + 100_000));
    End::of(&state_dir, &quiet_sessions(), &quiet_docker())
        .reap_with(&mut conn, &host_live)
        .unwrap();
    assert!(keep::Keep::on(&conn)
        .note_get(crate::event::ASKING, "T-12-plan")
        .unwrap()
        .is_none());
}

fn waiting_agy(conn: &mut Db, cli: prw_core::cli::Cli, began: i64, task: &str) -> SessionId {
    let id = sid("plan-PRJ-1");
    let record = Record {
        kind: prw_core::session::Kind::Plan,
        host: Some(id.clone()),
        since: began,
        began,
        state: "starting".into(),
        cli,
        ..Record::new(id.clone())
    };
    Record::claim(conn, &record, false).unwrap();
    Record::set_first(conn, &id, task).unwrap();
    id
}

fn reap_at(state_dir: &StateDir, conn: &mut Db, host: &FakeHost, now: i64) {
    std::env::set_var("PRW_NOW", prw_types::clock::stamp(now));
    End::of(state_dir, &quiet_sessions(), &quiet_docker())
        .reap_with(conn, host)
        .unwrap();
}

#[test]
fn an_agy_session_no_hook_was_heard_from_gets_its_opening_line_again_each_minute() {
    let dir = Dir::new("agy-unheard");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let began = 1_800_000_000;
    let id = waiting_agy(&mut conn, prw_core::cli::Cli::Agy, began, "plan PRJ-1");
    let host = FakeHost {
        up_since: began + 40,
        ..FakeHost::new(&[])
    };

    for (after, opened) in [(90, 0), (100, 1), (130, 1), (160, 2)] {
        reap_at(&state_dir, &mut conn, &host, began + after);
        assert_eq!(*host.opened.borrow(), opened, "after {after} s");
    }
    let kept = Record::get(&conn, &id).unwrap().unwrap();
    assert_eq!(
        (kept.state.as_str(), kept.first.as_str()),
        ("starting", "plan PRJ-1")
    );
    assert_eq!((*host.ended.borrow(), *host.restarted.borrow()), (0, 0));
}

#[test]
fn only_an_agy_session_whose_task_still_waits_is_opened_again() {
    let began = 1_800_000_000;
    for (name, cli, task) in [
        ("claude", prw_core::cli::Cli::Claude, "plan PRJ-1"),
        ("wordless", prw_core::cli::Cli::Agy, ""),
    ] {
        let dir = Dir::new(name);
        let state_dir = StateDir::new(&dir.0);
        let mut conn = store::open(&state_dir.db()).unwrap();
        waiting_agy(&mut conn, cli, began, task);
        let host = FakeHost::new(&[]);

        reap_at(&state_dir, &mut conn, &host, began + 200);

        assert_eq!(*host.opened.borrow(), 0, "{name}");
    }
}

#[test]
fn an_agy_session_never_heard_is_closed_at_the_limit_though_its_conversation_grows() {
    let dir = Dir::new("agy-never-heard");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let home = dir.0.join("home");
    std::env::set_var("HOME", &home);
    let now = prw_types::clock::now() + 60;
    let id = waiting_agy(
        &mut conn,
        prw_core::cli::Cli::Agy,
        now - 11 * 60,
        "plan PRJ-1",
    );
    Record::set_conversation(&mut conn, &id, &"conv-agy-never".parse().unwrap()).unwrap();
    let logs = home.join(".gemini/antigravity-cli/brain/conv-agy-never/.system_generated/logs");
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::write(logs.join("transcript_full.jsonl"), "{}\n").unwrap();
    let host = FakeHost::new(&[]);

    reap_at(&state_dir, &mut conn, &host, now);

    let closed = Record::get(&conn, &id).unwrap().unwrap();
    assert_eq!(
        (closed.state.as_str(), closed.ended_why.as_str()),
        ("ended", "starting too long")
    );
    assert_eq!(closed.first, "plan PRJ-1");
    assert_eq!(*host.ended.borrow(), 1);
}

struct SilentHost(fn(&str) -> ClientError);

impl Host for SilentHost {
    fn info(&self, host: &prw_types::SessionId) -> Result<serde_json::Value, ClientError> {
        Err(self.0(host.as_str()))
    }

    fn screen(&self, host: &prw_types::SessionId) -> Result<serde_json::Value, ClientError> {
        Err(self.0(host.as_str()))
    }

    fn press(&self, host: &prw_types::SessionId, _keys: &[u8]) -> Result<(), ClientError> {
        Err(self.0(host.as_str()))
    }

    fn end(&self, _host: &prw_types::SessionId) {}

    fn wait_gone(&self, host: &prw_types::SessionId, _limit: Duration) -> Life {
        Life::of(&self.info(host))
    }

    fn trust(&self, _folder: &Path) {}

    fn open(&self, _session: &Record) -> Result<(), ClientError> {
        Ok(())
    }

    fn restart(&self, _id: &prw_types::SessionId, _input: &str) -> Result<(), Error> {
        Ok(())
    }
}

#[test]
fn a_working_session_whose_host_is_slow_to_answer_is_not_ended() {
    let dir = Dir::new("silent");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let began = 1_000_000;
    insert_starting(&mut conn, "orders-167-review", &dir.0, began);
    Record::set_state(&mut conn, &sid("orders-167-review"), Session::Working).unwrap();

    std::env::set_var("PRW_NOW", prw_types::clock::stamp(began + 100));
    let slow = SilentHost(|id| ClientError::Session {
        id: id.into(),
        why: std::io::Error::new(std::io::ErrorKind::TimedOut, "no answer in 10s"),
    });
    End::of(&state_dir, &quiet_sessions(), &quiet_docker())
        .reap_with(&mut conn, &slow)
        .unwrap();

    let kept = Record::get(&conn, &sid("orders-167-review"))
        .unwrap()
        .unwrap();
    assert_eq!(
        (kept.state.as_str(), kept.ended_why.as_str()),
        ("working", "")
    );
}

#[test]
fn a_session_whose_host_is_still_coming_up_is_not_ended() {
    let dir = Dir::new("coming-up");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let began = 1_000_000;
    insert_starting(&mut conn, "orders-167-review", &dir.0, began);

    std::env::set_var("PRW_NOW", prw_types::clock::stamp(began + 45));
    let absent = SilentHost(|id| ClientError::NotRunning(id.into()));
    End::of(&state_dir, &quiet_sessions(), &quiet_docker())
        .reap_with(&mut conn, &absent)
        .unwrap();

    let kept = Record::get(&conn, &sid("orders-167-review"))
        .unwrap()
        .unwrap();
    assert_eq!(
        (kept.state.as_str(), kept.ended_why.as_str()),
        ("starting", ""),
        "the launch waits 60 s for the host, the reaper only 30"
    );
}

#[test]
fn a_starting_session_whose_host_is_gone_past_the_grace_is_ended() {
    let dir = Dir::new("gone-past-grace");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let began = 1_000_000;
    insert_starting(&mut conn, "orders-167-review", &dir.0, began);

    std::env::set_var("PRW_NOW", prw_types::clock::stamp(began + 100));
    let absent = SilentHost(|id| ClientError::NotRunning(id.into()));
    End::of(&state_dir, &quiet_sessions(), &quiet_docker())
        .reap_with(&mut conn, &absent)
        .unwrap();

    let ended = Record::get(&conn, &sid("orders-167-review"))
        .unwrap()
        .unwrap();
    assert_eq!(
        (ended.state.as_str(), ended.ended_why.as_str()),
        ("ended", "its window closed")
    );
}

fn worked_session(dir: &Dir, conn: &mut Db, cli: prw_core::cli::Cli) -> Record {
    let claude = dir.0.join("claude");
    std::env::set_var("CLAUDE_CONFIG_DIR", &claude);
    let folder = dir.0.join("job");
    std::fs::create_dir_all(&folder).unwrap();
    let slug: String = folder
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let logs = claude.join("projects").join(slug);
    std::fs::create_dir_all(&logs).unwrap();
    let turn = |at: &str| {
        json!({"type": "user", "timestamp": at, "message": {"content": "go"}}).to_string() + "\n"
    };
    std::fs::write(
        logs.join("conv-1.jsonl"),
        turn("2026-11-04T10:00:00.000Z") + &turn("2026-11-04T10:05:00.000Z"),
    )
    .unwrap();
    let wanted = Record {
        kind: prw_core::session::Kind::Build,
        key: crate::sessionkey::SessionKey::parse("PRJ-2"),
        job: "build".into(),
        host: Some(sid("PRJ-2-orders-build")),
        conversation: "conv-1".parse().ok(),
        since: 1_000_000,
        began: 1_000_000,
        state: "starting".into(),
        folder: folder.display().to_string(),
        cli,
        ..Record::new(sid("PRJ-2-orders-build"))
    };
    Record::claim(conn, &wanted, false).unwrap();
    Record::get(conn, &wanted.id).unwrap().unwrap()
}

fn gone_host() -> MockSessions {
    let mut sessions = MockSessions::new();
    sessions.expect_end().returning(|_| Ok(()));
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions
}

fn subtask(key: &prw_types::ticketkey::TicketKey) -> prw_core::jira::ticket::Ticket {
    prw_core::jira::ticket::Ticket {
        parent: Some(prw_core::jira::ticket::TicketParent {
            key: "PRJ-1".parse().unwrap(),
            summary: String::new(),
        }),
        ..prw_core::jira::ticket::Ticket::stub(key.clone())
    }
}

#[test]
fn a_session_started_again_while_its_host_goes_keeps_its_folder() {
    let dir = Dir::new("again");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let session = worked_session(&dir, &mut conn, prw_core::cli::Cli::Claude);
    let hooks = crate::sessionfolder::SessionFolder::at(&state_dir, &session.id)
        .root()
        .join("hooks.json");
    let (again, again_hooks, again_state) = (session.clone(), hooks.clone(), StateDir::new(&dir.0));
    let mut host = MockSessions::new();
    host.expect_end().returning(move |_| {
        let mut other = store::open(&again_state.db()).unwrap();
        let claimed = Record::claim(&mut other, &again, true).unwrap();
        assert_eq!(claimed, crate::record::Claim::Resumed(again.id.clone()));
        std::fs::create_dir_all(again_hooks.parent().unwrap()).unwrap();
        std::fs::write(&again_hooks, "{}").unwrap();
        Ok(())
    });
    host.expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));

    End::of(&state_dir, &host, &quiet_docker())
        .close(&mut conn, &session)
        .unwrap();

    let now = Record::get(&conn, &session.id).unwrap().unwrap();
    assert_eq!(now.state, "starting");
    assert!(
        hooks.is_file(),
        "the end of the last run removed the folder of the new one"
    );
}

#[test]
fn a_normal_end_removes_the_sessions_folder() {
    let dir = Dir::new("normal-end-folder");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    insert_starting(&mut conn, "orders-167-review", &dir.0, 1_000_000);
    let session = Record::get(&conn, &sid("orders-167-review"))
        .unwrap()
        .unwrap();
    let folder = state_dir.session_agents(&session.id);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("hooks.json"), "{}").unwrap();

    End::of(&state_dir, &gone_host(), &quiet_docker())
        .close(&mut conn, &session)
        .unwrap();

    assert!(!folder.exists());
}

#[test]
fn a_failed_record_read_in_finish_keeps_the_sessions_folder() {
    let dir = Dir::new("failed-read-finish");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let id = sid("orders-169-review");
    let folder = state_dir.session_agents(&id);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("hooks.json"), "{}").unwrap();
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began) VALUES ('orders-169-review', 'broken', '', '', '', '', '', 0, 'ended', 0)",
            [],
        )
    })
    .unwrap();
    let session = Record::new(id);

    End::of(&state_dir, &gone_host(), &quiet_docker()).finish(&mut conn, &session.hosted());

    assert!(folder.is_dir());
}

#[test]
fn wait_gone_treats_timeout_as_silent_not_gone() {
    let dir = Dir::new("wait-gone-silent");
    let state_dir = StateDir::new(&dir.0);
    let mut sessions = MockSessions::new();
    sessions.expect_info().returning(|id| {
        Err(ClientError::Session {
            id: id.to_string(),
            why: std::io::Error::new(std::io::ErrorKind::TimedOut, "no answer in 10s"),
        })
    });

    let life = End::of(&state_dir, &sessions, &quiet_docker())
        .wait_gone(&sid("orders-167-review"), Duration::from_millis(30));

    assert_eq!(life, Life::Silent);
}

#[test]
fn overdue_close_logs_when_host_does_not_go() {
    let dir = Dir::new("overdue-stays");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let began = 1_000_000;
    insert_starting(&mut conn, "orders-167-review", &dir.0, began);
    let mut host = FakeHost::new(&["Claude Code v1", "Loading..."]);
    host.stays_alive = true;
    std::env::set_var("PRW_NOW", prw_types::clock::stamp(began + 601));

    let ((), said) = prw_core::log::captured(|| {
        End::of(&state_dir, &quiet_sessions(), &quiet_docker())
            .reap_with(&mut conn, &host)
            .unwrap();
    });

    assert_eq!(
        said.iter()
            .filter(|line| line.as_str() == "orders-167-review: its host did not go")
            .count(),
        1,
        "{said:?}"
    );
}

#[test]
fn reap_trust_restart_through_real_host_claims_and_starts_once() {
    use std::sync::{
        atomic::{AtomicBool, Ordering as AtomicOrdering},
        Arc,
    };

    let dir = Dir::new("real-trust-restart");
    let state_dir = StateDir::new(&dir.0);
    let home = dir.0.join("home");
    let bin = home.join(".local/bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("claude"), "#!/bin/sh\n").unwrap();
    let release = dir.0.join("release");
    let skill = release.join("skills/prw-pr-review");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(
        skill.join("SKILL.md"),
        "---\nname: prw-pr-review\n---\nbody\n",
    )
    .unwrap();
    std::env::set_var("HOME", &home);
    std::env::set_var("CLAUDE_CONFIG_DIR", dir.0.join("claude"));
    std::env::set_var("PRW_RELEASE_DIR", &release);
    std::env::set_var("PRW_PLACES", &bin);

    let mut conn = store::open(&state_dir.db()).unwrap();
    let job_dir = dir.0.join("orders-167-review");
    std::fs::create_dir_all(&job_dir).unwrap();
    let began = 1_000_000;
    insert_starting(&mut conn, "orders-167-review", &job_dir, began);

    let running = Arc::new(AtomicBool::new(true));
    let info_running = Arc::clone(&running);
    let end_running = Arc::clone(&running);
    let mut sessions = MockSessions::new();
    sessions.expect_info().returning(move |id| {
        if info_running.load(AtomicOrdering::SeqCst) {
            Ok(json!({"id": id.as_str(), "attached": false}))
        } else {
            Err(ClientError::NotRunning(id.to_string()))
        }
    });
    sessions
        .expect_screen()
        .returning(|_| Ok(json!({"lines": TRUST_SCREEN})));
    sessions.expect_press().returning(|_, _| Ok(()));
    sessions.expect_end().returning(move |_| {
        end_running.store(false, AtomicOrdering::SeqCst);
        Ok(())
    });
    sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));

    let docker = quiet_docker();
    let end = End::of(&state_dir, &sessions, &docker);
    std::env::set_var("PRW_NOW", prw_types::clock::stamp(began + 60));
    end.reap(&mut conn).unwrap();

    std::env::set_var("PRW_NOW", prw_types::clock::stamp(began + 120));
    end.reap(&mut conn).unwrap();

    let kept = Record::get(&conn, &sid("orders-167-review"))
        .unwrap()
        .unwrap();
    assert_eq!(kept.state, "starting");
}

fn seconds_logged_when_the_ticket_moves(conn: &mut Db, state_dir: &StateDir) -> i64 {
    use std::sync::atomic::AtomicI64;
    use std::sync::Arc;
    let logged = Arc::new(AtomicI64::new(0));
    let seen = Arc::clone(&logged);
    let mut board = prw_core::ticketboard::MockTicketBoard::new();
    board
        .expect_read_ticket()
        .returning(|key, _| Ok(subtask(key)));
    board.expect_log_work().returning(move |_, work| {
        seen.fetch_add(work.seconds, Ordering::SeqCst);
        Ok(prw_core::jira::Wrote::Posted("5".into()))
    });
    Worked::of(state_dir).log_live(conn, &board, "PRJ-2");
    logged.load(Ordering::SeqCst)
}

#[test]
fn time_of_a_session_closed_with_no_board_is_logged_at_the_tickets_next_move() {
    let dir = Dir::new("no-board");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let session = worked_session(&dir, &mut conn, prw_core::cli::Cli::Claude);
    End::of(&state_dir, &gone_host(), &quiet_docker())
        .close(&mut conn, &session)
        .unwrap();

    assert_eq!(
        seconds_logged_when_the_ticket_moves(&mut conn, &state_dir),
        300
    );
}

#[test]
fn the_time_of_a_live_session_is_logged_at_the_tickets_next_move() {
    let dir = Dir::new("live-move");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    worked_session(&dir, &mut conn, prw_core::cli::Cli::Claude);

    assert_eq!(
        seconds_logged_when_the_ticket_moves(&mut conn, &state_dir),
        300
    );
}

fn insert_live_cli(
    conn: &mut Db,
    id: &str,
    cli: prw_core::cli::Cli,
    kind: prw_core::session::Kind,
    began: i64,
    first: &str,
) {
    let rec = Record {
        kind,
        key: crate::sessionkey::SessionKey::parse(id),
        job: kind.word().into(),
        host: Some(sid(id)),
        conversation: "conv-1".parse().ok(),
        since: began,
        began,
        state: "working".into(),
        folder: "/work".into(),
        cli,
        ..Record::new(sid(id))
    };
    Record::claim(conn, &rec, false).unwrap();
    Record::set_first(conn, &sid(id), first).unwrap();
    if first.is_empty() {
        Record::set_state(conn, &sid(id), Session::Working).unwrap();
    }
}

#[test]
fn reap_restarts_gone_session_once_with_right_words_for_both_clis() {
    let began = 1_000_000;
    for cli in [prw_core::cli::Cli::Claude, prw_core::cli::Cli::Agy] {
        let dir = Dir::new(&format!("gone-words-{}", cli.word()));
        let state_dir = StateDir::new(&dir.0);
        let mut conn = store::open(&state_dir.db()).unwrap();

        insert_live_cli(
            &mut conn,
            "fix-heard",
            cli,
            prw_core::session::Kind::Fix,
            began,
            "",
        );
        let host = FakeHost::gone(state_dir.db());
        reap_at(&state_dir, &mut conn, &host, began + 100);
        assert_eq!(
            host.restarted_calls.borrow().as_slice(),
            &[(sid("fix-heard"), crate::record::GO_ON.to_string())]
        );
        assert!(
            Record::get(&conn, &sid("fix-heard"))
                .unwrap()
                .unwrap()
                .restarted
        );

        insert_live_cli(
            &mut conn,
            "fix-unheard",
            cli,
            prw_core::session::Kind::Fix,
            began,
            "fix orders#1",
        );
        reap_at(&state_dir, &mut conn, &host, began + 140);
        assert_eq!(
            host.restarted_calls.borrow().last().unwrap(),
            &(sid("fix-unheard"), "fix orders#1".to_string())
        );

        insert_live_cli(
            &mut conn,
            "chat-1",
            cli,
            prw_core::session::Kind::Chat,
            began,
            "",
        );
        reap_at(&state_dir, &mut conn, &host, began + 180);
        assert_eq!(
            host.restarted_calls.borrow().last().unwrap(),
            &(sid("chat-1"), String::new())
        );
    }
}

#[test]
fn reap_ends_gone_session_when_restarted_done_mine_or_closed_and_ignores_timeout() {
    let began = 1_000_000;
    for cli in [prw_core::cli::Cli::Claude, prw_core::cli::Cli::Agy] {
        let dir = Dir::new(&format!("gone-no-restart-{}", cli.word()));
        let state_dir = StateDir::new(&dir.0);
        let mut conn = store::open(&state_dir.db()).unwrap();

        insert_live_cli(
            &mut conn,
            "was-restarted",
            cli,
            prw_core::session::Kind::Fix,
            began,
            "",
        );
        Record::set_restarted(&mut conn, &sid("was-restarted"), true).unwrap();

        insert_live_cli(
            &mut conn,
            "was-done",
            cli,
            prw_core::session::Kind::Fix,
            began,
            "",
        );
        conn.write(|tx| {
            tx.exec(
                "INSERT INTO dones (key, job, outcome, at, taken) VALUES ('orders#1', 'was-done', 'staged', ?1, 1)",
                [began + 10],
            )
        })
        .unwrap();

        insert_live_cli(
            &mut conn,
            "kind-mine",
            cli,
            prw_core::session::Kind::Mine,
            began,
            "",
        );

        insert_live_cli(
            &mut conn,
            "was-closed",
            cli,
            prw_core::session::Kind::Fix,
            began,
            "",
        );
        let closed_rec = Record::get(&conn, &sid("was-closed")).unwrap().unwrap();
        End::of(&state_dir, &gone_host(), &quiet_docker())
            .close(&mut conn, &closed_rec)
            .unwrap();

        let host = FakeHost::gone(state_dir.db());
        reap_at(&state_dir, &mut conn, &host, began + 100);
        assert_eq!(*host.restarted.borrow(), 0, "{}", cli.word());
        for id in ["was-restarted", "was-done", "kind-mine", "was-closed"] {
            assert_eq!(
                Record::get(&conn, &sid(id)).unwrap().unwrap().state,
                "ended",
                "{} {id}",
                cli.word()
            );
        }

        insert_live_cli(
            &mut conn,
            "timed-out",
            cli,
            prw_core::session::Kind::Fix,
            began,
            "",
        );
        let slow = SilentHost(|id| ClientError::Session {
            id: id.into(),
            why: std::io::Error::new(std::io::ErrorKind::TimedOut, "slow"),
        });
        std::env::set_var("PRW_NOW", prw_types::clock::stamp(began + 100));
        End::of(&state_dir, &quiet_sessions(), &quiet_docker())
            .reap_with(&mut conn, &slow)
            .unwrap();
        assert_eq!(
            Record::get(&conn, &sid("timed-out"))
                .unwrap()
                .unwrap()
                .state,
            "working",
            "{}",
            cli.word()
        );
    }
}

#[test]
fn reap_keeps_going_and_logs_once_when_restart_fails() {
    let began = 1_000_000;
    for cli in [prw_core::cli::Cli::Claude, prw_core::cli::Cli::Agy] {
        let dir = Dir::new(&format!("gone-fail-{}", cli.word()));
        let state_dir = StateDir::new(&dir.0);
        let mut conn = store::open(&state_dir.db()).unwrap();

        insert_live_cli(
            &mut conn,
            "a-fails",
            cli,
            prw_core::session::Kind::Fix,
            began,
            "",
        );
        insert_live_cli(
            &mut conn,
            "b-already",
            cli,
            prw_core::session::Kind::Fix,
            began + 1,
            "",
        );
        Record::set_restarted(&mut conn, &sid("b-already"), true).unwrap();

        let mut host = FakeHost::gone(state_dir.db());
        host.restart_ok = false;
        std::env::set_var("PRW_NOW", prw_types::clock::stamp(began + 100));
        let (res, said) = prw_core::log::captured(|| {
            End::of(&state_dir, &quiet_sessions(), &quiet_docker()).reap_with(&mut conn, &host)
        });
        assert!(res.is_ok(), "{}", cli.word());
        assert_eq!(
            Record::get(&conn, &sid("a-fails")).unwrap().unwrap().state,
            "ended"
        );
        assert!(
            !Record::get(&conn, &sid("a-fails"))
                .unwrap()
                .unwrap()
                .restarted,
            "{}",
            cli.word()
        );
        assert_eq!(
            Record::get(&conn, &sid("b-already"))
                .unwrap()
                .unwrap()
                .state,
            "ended"
        );
        let fail_logs: Vec<_> = said
            .iter()
            .filter(|line| line.contains("a-fails") && line.contains("boom"))
            .collect();
        assert_eq!(fail_logs.len(), 1, "{said:?}");
    }
}

#[test]
fn reap_starts_at_most_one_gone_session_per_thirty_seconds() {
    let dir = Dir::new("gone-paced");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let began = 1_000_000;
    for (offset, id) in [(0, "s-1"), (1, "s-2"), (2, "s-3")] {
        insert_live_cli(
            &mut conn,
            id,
            prw_core::cli::Cli::Claude,
            prw_core::session::Kind::Fix,
            began + offset,
            "",
        );
    }

    let host = FakeHost::gone(state_dir.db());
    reap_at(&state_dir, &mut conn, &host, began + 100);
    assert_eq!(*host.restarted.borrow(), 1);
    assert_eq!(host.restarted_calls.borrow()[0].0, sid("s-1"));
    assert_eq!(
        Record::get(&conn, &sid("s-2")).unwrap().unwrap().state,
        "working"
    );
    assert_eq!(
        Record::get(&conn, &sid("s-3")).unwrap().unwrap().state,
        "working"
    );

    reap_at(&state_dir, &mut conn, &host, began + 115);
    assert_eq!(*host.restarted.borrow(), 1);
    assert_eq!(
        Record::get(&conn, &sid("s-2")).unwrap().unwrap().state,
        "working"
    );

    reap_at(&state_dir, &mut conn, &host, began + 130);
    assert_eq!(*host.restarted.borrow(), 2);
    assert_eq!(host.restarted_calls.borrow()[1].0, sid("s-2"));
    assert_eq!(
        Record::get(&conn, &sid("s-3")).unwrap().unwrap().state,
        "working"
    );
}

#[test]
fn reap_ends_gone_review_when_its_pass_is_paused_or_ended() {
    let dir = Dir::new("gone-review-pass");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let began = 1_000_000;
    for (id, pr, pass_state) in [
        ("rev-paused", "orders#1", "paused"),
        ("rev-ended", "orders#2", "ended"),
    ] {
        let rec = Record {
            kind: prw_core::session::Kind::Review,
            key: crate::sessionkey::SessionKey::parse(pr),
            pr: pr.into(),
            job: "review".into(),
            host: Some(sid(id)),
            conversation: "conv-1".parse().ok(),
            since: began,
            began,
            state: "working".into(),
            folder: "/work".into(),
            ..Record::new(sid(id))
        };
        Record::claim(&mut conn, &rec, false).unwrap();
        Record::set_state(&mut conn, &sid(id), Session::Working).unwrap();
        conn.write(|tx| {
            tx.exec(
                "INSERT INTO states (tbl, key, state, version, since, \"by\", why)
                 VALUES ('pass', ?1, ?2, 1, ?3, 'you', '')",
                rusqlite::params![pr, pass_state, began],
            )
        })
        .unwrap();
    }

    let host = FakeHost::gone(state_dir.db());
    reap_at(&state_dir, &mut conn, &host, began + 100);
    assert_eq!(*host.restarted.borrow(), 0);
    for id in ["rev-paused", "rev-ended"] {
        assert_eq!(
            Record::get(&conn, &sid(id)).unwrap().unwrap().state,
            "ended",
            "{id}"
        );
    }
}

#[test]
fn reap_does_not_restart_a_gone_review_when_its_pass_is_unreadable() {
    let dir = Dir::new("gone-review-unread-pass");
    let state_dir = StateDir::new(&dir.0);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let began = 1_000_000;
    let rec = Record {
        kind: prw_core::session::Kind::Review,
        key: crate::sessionkey::SessionKey::parse("orders#1"),
        pr: "orders#1".into(),
        job: "review".into(),
        host: Some(sid("rev-unread")),
        conversation: "conv-1".parse().ok(),
        since: began,
        began,
        state: "working".into(),
        folder: "/work".into(),
        ..Record::new(sid("rev-unread"))
    };
    Record::claim(&mut conn, &rec, false).unwrap();
    Record::set_state(&mut conn, &sid("rev-unread"), Session::Working).unwrap();
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why)
             VALUES ('pass', 'orders#1', 'unread', 1, ?1, 'you', '')",
            rusqlite::params![began],
        )
    })
    .unwrap();

    let host = FakeHost::gone(state_dir.db());
    reap_at(&state_dir, &mut conn, &host, began + 100);
    assert_eq!(*host.restarted.borrow(), 0);
    let kept = Record::get(&conn, &sid("rev-unread")).unwrap().unwrap();
    assert_eq!(
        (kept.state.as_str(), kept.ended_why.as_str()),
        ("working", "")
    );

    conn.write(|tx| {
        tx.exec(
            "UPDATE states SET state = 'ended' WHERE tbl = 'pass' AND key = 'orders#1'",
            [],
        )
    })
    .unwrap();
    reap_at(&state_dir, &mut conn, &host, began + 110);
    assert_eq!(*host.restarted.borrow(), 0);
    let ended = Record::get(&conn, &sid("rev-unread")).unwrap().unwrap();
    assert_eq!(
        (ended.state.as_str(), ended.ended_why.as_str()),
        ("ended", "its window closed")
    );
}

#[test]
fn reap_stops_working_claude_session_showing_subscription_ended_screen() {
    let dir = Dir::new("claude-subscription-ended");
    let state_dir = StateDir::new(&dir.0);
    std::fs::create_dir_all(&state_dir).unwrap();
    std::fs::write(
        state_dir.config(),
        r#"{"sessions":{"cli":"claude","usage_fallback":false}}"#,
    )
    .unwrap();
    let mut conn = store::open(&state_dir.db()).unwrap();
    let began = 1_000_000;
    let rec = Record {
        kind: prw_core::session::Kind::Build,
        key: crate::sessionkey::SessionKey::parse("PRJ-99"),
        job: "build".into(),
        host: Some(sid("PRJ-99-orders-build")),
        cli: prw_core::cli::Cli::Claude,
        since: began,
        began,
        state: "working".into(),
        folder: dir.0.display().to_string(),
        ..Record::new(sid("PRJ-99-orders-build"))
    };
    Record::claim(&mut conn, &rec, false).unwrap();
    Record::set_state(&mut conn, &rec.id, Session::Working).unwrap();

    let host = FakeHost::new(&[
        "Claude Code can't use your Claude subscription",
        "Your subscription has ended or payment is past due.",
        "> Once fixed, send a message",
    ]);
    reap_at(&state_dir, &mut conn, &host, began + 30);

    assert_eq!(*host.ended.borrow(), 1, "host must be stopped");
    let kept = Record::get(&conn, &rec.id).unwrap().unwrap();
    assert_eq!(kept.state, "ended");
    assert!(
        kept.ended_why.to_lowercase().contains("subscription"),
        "{}",
        kept.ended_why
    );
    let errors = prw_errors::Record::list(&conn, false).unwrap();
    assert!(
        errors
            .iter()
            .any(|err| err.message.to_lowercase().contains("subscription")),
        "{errors:?}"
    );
    assert!(
        PlanHold::refused(&conn, prw_core::cli::Cli::Claude)
            .unwrap()
            .is_some(),
        "subscription refusal must be recorded"
    );
}

#[cfg(unix)]
#[test]
fn reap_fails_over_working_claude_session_when_subscription_refused_and_agy_healthy() {
    use std::os::unix::fs::PermissionsExt;

    let dir = Dir::new("claude-sub-failover-agy");
    let state_dir = StateDir::new(&dir.0);
    std::fs::create_dir_all(&state_dir).unwrap();
    std::fs::write(
        state_dir.config(),
        r#"{"sessions":{"cli":"claude","usage_fallback":true}}"#,
    )
    .unwrap();
    let bin = dir.0.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let agy = bin.join("agy");
    std::fs::write(&agy, "#!/bin/sh\necho 'gemini-4-neon  Gemini Neon'\n").unwrap();
    std::fs::set_permissions(&agy, std::fs::Permissions::from_mode(0o755)).unwrap();
    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    prw_core::cli::providers::Providers::clear_cache();

    let mut conn = store::open(&state_dir.db()).unwrap();
    let began = 1_000_000;
    let rec = Record {
        kind: prw_core::session::Kind::Build,
        key: crate::sessionkey::SessionKey::parse("PRJ-100"),
        job: "build".into(),
        host: Some(sid("PRJ-100-orders-build")),
        cli: prw_core::cli::Cli::Claude,
        since: began,
        began,
        state: "working".into(),
        folder: dir.0.display().to_string(),
        ..Record::new(sid("PRJ-100-orders-build"))
    };
    Record::claim(&mut conn, &rec, false).unwrap();
    Record::set_state(&mut conn, &rec.id, Session::Working).unwrap();

    let host = FakeHost::new(&[
        "Claude Code can't use your Claude subscription",
        "> Once fixed, send a message",
    ]);
    reap_at(&state_dir, &mut conn, &host, began + 30);

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    prw_core::cli::providers::Providers::clear_cache();

    assert_eq!(*host.ended.borrow(), 1);
    assert_eq!(*host.restarted.borrow(), 1, "must trigger failover");
    assert!(PlanHold::refused(&conn, prw_core::cli::Cli::Claude)
        .unwrap()
        .is_some());
}

#[test]
fn reap_leaves_a_review_showing_subscription_refusal_to_its_plan_limit_run() {
    let dir = Dir::new("review-subscription-refused");
    let state_dir = StateDir::new(&dir.0);
    std::fs::create_dir_all(&state_dir).unwrap();
    std::fs::write(
        state_dir.config(),
        r#"{"sessions":{"cli":"claude","usage_fallback":true}}"#,
    )
    .unwrap();
    let mut conn = store::open(&state_dir.db()).unwrap();
    let began = 1_000_000;
    let rec = Record {
        kind: prw_core::session::Kind::Review,
        key: crate::sessionkey::SessionKey::parse("PRJ-101"),
        job: "review".into(),
        host: Some(sid("PRJ-101-orders-review")),
        cli: prw_core::cli::Cli::Claude,
        since: began,
        began,
        state: "working".into(),
        folder: dir.0.display().to_string(),
        ..Record::new(sid("PRJ-101-orders-review"))
    };
    Record::claim(&mut conn, &rec, false).unwrap();
    Record::set_state(&mut conn, &rec.id, Session::Working).unwrap();

    let host = FakeHost::new(&[
        "Claude Code can't use your Claude subscription",
        "> Once fixed, send a message",
    ]);
    reap_at(&state_dir, &mut conn, &host, began + 30);

    assert_eq!(*host.ended.borrow(), 0, "the reaper must not stop a review");
    assert_eq!(*host.restarted.borrow(), 0, "and must not fail it over");
    let kept = Record::get(&conn, &rec.id).unwrap().unwrap();
    assert_eq!(kept.state, "working");
    assert!(PlanHold::refused(&conn, prw_core::cli::Cli::Claude)
        .unwrap()
        .is_none());
}

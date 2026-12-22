use super::*;
use crate::debt::Debt;
use crate::record::Change;
use crate::sessionkey::SessionKey;
use crate::Session;
use prw_core::cli::Cli;
use prw_core::jira::ticket::{Ticket, TicketParent};
use prw_core::ticketboard::MockTicketBoard;
use prw_store::keep::Keep;
use prw_store::store;
use prw_types::fresh_dir;
use prw_types::{clock, SessionId};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

static RUN: AtomicU32 = AtomicU32::new(0);

struct World {
    root: PathBuf,
    state_dir: StateDir,
    conn: Db,
}

impl World {
    fn new(name: &str) -> Self {
        let root = fresh_dir(&format!(
            "prw-worked-{}-{name}",
            RUN.fetch_add(1, Ordering::SeqCst)
        ));
        std::env::set_var("CLAUDE_CONFIG_DIR", root.join("claude"));
        let state_dir = StateDir::new(&root);
        let conn = store::open(&state_dir.db()).unwrap();
        Self {
            root,
            state_dir,
            conn,
        }
    }

    fn session(&mut self, key: &str, kind: Kind, turns: &[&str]) -> Record {
        let id = format!("{key}-orders-{}", kind.word())
            .parse::<SessionId>()
            .unwrap();
        let folder = self.root.join(format!("job-{id}"));
        std::fs::create_dir_all(&folder).unwrap();
        let slug: String = folder
            .to_string_lossy()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let logs = self.root.join("claude").join("projects").join(slug);
        std::fs::create_dir_all(&logs).unwrap();
        let lines: String = turns
            .iter()
            .map(|at| {
                let entry = serde_json::json!({"type": "user", "timestamp": format!("2026-11-04T{at}:00.000Z"), "message": {"content": "go"}});
                entry.to_string() + "\n"
            })
            .collect();
        std::fs::write(logs.join("conv-1.jsonl"), lines).unwrap();
        let wanted = Record {
            kind,
            key: SessionKey::parse(key),
            job: kind.word().into(),
            host: Some(id.clone()),
            conversation: "conv-1".parse().ok(),
            since: 1_000_000,
            began: 1_000_000,
            state: "starting".into(),
            folder: folder.display().to_string(),
            cli: Cli::Claude,
            ..Record::new(id.clone())
        };
        Record::claim(&mut self.conn, &wanted, false).unwrap();
        Record::get(&self.conn, &id).unwrap().unwrap()
    }

    fn end(&mut self, session: &Record) {
        Record::set_state(&mut self.conn, &session.id, Session::Ended).unwrap();
    }

    fn age(&mut self, session: &Record, at: i64) {
        let owing = Debt::all(&self.conn)
            .into_iter()
            .find(|owing| owing.id == session.id)
            .unwrap();
        let note = serde_json::to_string(&Debt { at, ..owing.debt }).unwrap();
        Keep::on(&self.conn)
            .note_put("owes", session.id.as_str(), &note)
            .unwrap();
    }

    fn owed(&self) -> Vec<String> {
        Debt::all(&self.conn)
            .into_iter()
            .map(|owing| owing.id.to_string())
            .collect()
    }

    fn break_record(&mut self, session: &Record) {
        let id = session.id.as_str();
        self.conn
            .write(|tx| tx.exec("UPDATE sessions SET kind = 'broken' WHERE id = ?1", [id]))
            .unwrap();
        assert!(Record::get(&self.conn, &session.id).is_err());
    }

    fn open_errors(&self) -> Vec<prw_errors::Record> {
        prw_errors::Record::list(&self.conn, true)
            .unwrap()
            .into_iter()
            .filter(|row| row.recovered_at.is_none())
            .collect()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[derive(Clone, Default)]
struct Jira {
    posts: Arc<Mutex<Vec<(String, i64)>>>,
    reads: Arc<Mutex<Vec<String>>>,
    fails: Arc<Mutex<HashMap<String, Fail>>>,
    there: Arc<Mutex<bool>>,
}

impl Jira {
    fn fail(&self, key: &str, fail: Fail) {
        self.fails.lock().unwrap().insert(key.into(), fail);
    }

    fn mend(&self) {
        self.fails.lock().unwrap().clear();
    }

    fn posted(&self) -> Vec<(String, i64)> {
        self.posts.lock().unwrap().clone()
    }

    fn reads(&self) -> usize {
        self.reads.lock().unwrap().len()
    }

    fn board(&self) -> MockTicketBoard {
        let mut board = MockTicketBoard::new();
        let (reads, fails) = (Arc::clone(&self.reads), Arc::clone(&self.fails));
        board.expect_read_ticket().returning(move |key, _| {
            reads.lock().unwrap().push(key.to_string());
            if let Some(fail) = fails.lock().unwrap().get(key.as_str()) {
                return Err(fail.clone());
            }
            Ok(Ticket {
                parent: Some(TicketParent {
                    key: "PRJ-1".parse().unwrap(),
                    summary: String::new(),
                }),
                ..Ticket::stub(key.clone())
            })
        });
        let (posts, there) = (Arc::clone(&self.posts), Arc::clone(&self.there));
        board.expect_log_work().returning(move |key, work| {
            if *there.lock().unwrap() {
                return Ok(Wrote::AlreadyThere("7".into()));
            }
            posts.lock().unwrap().push((key.to_string(), work.seconds));
            Ok(Wrote::Posted("5".into()))
        });
        board
    }
}

fn away() -> Fail {
    Fail::Failed {
        status: None,
        line: "could not connect".into(),
    }
}

fn gone() -> Fail {
    Fail::Failed {
        status: Some(404),
        line: "no such ticket".into(),
    }
}

const FIVE_MINUTES: [&str; 2] = ["10:00", "10:05"];

#[test]
fn each_door_to_ended_leaves_what_the_session_owes() {
    let mut world = World::new("doors");
    let first = world.session("PRJ-2", Kind::Build, &FIVE_MINUTES);
    let second = world.session("PRJ-3", Kind::Build, &FIVE_MINUTES);
    let third = world.session("PRJ-4", Kind::Build, &FIVE_MINUTES);

    Record::set_state(&mut world.conn, &first.id, Session::Ended).unwrap();
    Record::end_as(&mut world.conn, &second.id, "its window closed").unwrap();
    let over = Change {
        state: Some(Session::Ended),
        event: "end",
        ..Change::default()
    };
    Record::change(&mut world.conn, &third.id, &over, clock::now()).unwrap();

    let mut owed = world.owed();
    owed.sort();
    assert_eq!(
        owed,
        [&first.id, &second.id, &third.id].map(ToString::to_string)
    );
    let keys: Vec<Vec<String>> = Debt::all(&world.conn)
        .into_iter()
        .map(|owing| owing.debt.keys)
        .collect();
    assert!(keys.contains(&vec!["PRJ-3".to_string()]));
}

#[test]
fn a_kind_that_logs_no_time_owes_nothing() {
    let mut world = World::new("review");
    let session = world.session("PRJ-2", Kind::Review, &FIVE_MINUTES);

    world.end(&session);

    assert_eq!(world.owed(), Vec::<String>::new());
}

#[test]
fn a_session_that_was_ended_already_owes_once() {
    let mut world = World::new("twice");
    let jira = Jira::default();
    let session = world.session("PRJ-2", Kind::Build, &FIVE_MINUTES);
    world.end(&session);
    Worked::of(&world.state_dir).pay(&mut world.conn, &jira.board());

    world.end(&session);

    assert_eq!(world.owed(), Vec::<String>::new());
}

#[test]
fn what_is_owed_is_logged_once_however_often_the_check_pays() {
    let mut world = World::new("once");
    let jira = Jira::default();
    let session = world.session("PRJ-2", Kind::Build, &FIVE_MINUTES);
    world.end(&session);

    Worked::of(&world.state_dir).pay(&mut world.conn, &jira.board());
    Worked::of(&world.state_dir).pay(&mut world.conn, &jira.board());

    assert_eq!(jira.posted(), [("PRJ-2".to_string(), 300)]);
    assert_eq!(world.owed(), Vec::<String>::new());
}

#[test]
fn an_entry_jira_has_already_is_not_posted_again_and_the_debt_is_cleared() {
    let mut world = World::new("there");
    let jira = Jira::default();
    *jira.there.lock().unwrap() = true;
    let session = world.session("PRJ-2", Kind::Build, &FIVE_MINUTES);
    world.end(&session);

    Worked::of(&world.state_dir).pay(&mut world.conn, &jira.board());

    assert_eq!(jira.posted(), []);
    assert_eq!(world.owed(), Vec::<String>::new());
}

#[test]
fn a_fix_session_with_two_tickets_pays_the_second_when_the_first_is_in() {
    let mut world = World::new("split");
    let jira = Jira::default();
    let session = world.session("PRJ-2", Kind::Fix, &["10:00", "10:10"]);
    for (pr, ticket) in [("org/repo#1", "PRJ-2"), ("org/repo#2", "PRJ-3")] {
        Keep::on(&world.conn)
            .note_put(
                "pushed",
                pr,
                &serde_json::json!({"own": session.id.as_str()}).to_string(),
            )
            .unwrap();
        Keep::on(&world.conn)
            .put_picture(
                prw_pr::engine::PR,
                pr,
                1,
                &serde_json::json!({"ticket": ticket}).to_string(),
            )
            .unwrap();
    }
    world.end(&session);
    Keep::on(&world.conn)
        .picture_keys(prw_pr::engine::PR)
        .unwrap()
        .iter()
        .for_each(|pr| {
            world
                .conn
                .write(|tx| tx.exec("DELETE FROM pictures WHERE key = ?1", [pr]))
                .unwrap();
        });
    jira.fail("PRJ-3", away());

    Worked::of(&world.state_dir).pay(&mut world.conn, &jira.board());

    assert_eq!(jira.posted(), [("PRJ-2".to_string(), 300)]);
    assert_eq!(world.owed().len(), 1);
    jira.mend();

    Worked::of(&world.state_dir).pay(&mut world.conn, &jira.board());

    assert_eq!(
        jira.posted(),
        [("PRJ-2".to_string(), 300), ("PRJ-3".to_string(), 300)]
    );
    assert_eq!(world.owed(), Vec::<String>::new());
    assert_eq!(world.open_errors().len(), 0);
}

#[test]
fn a_share_under_a_minute_is_not_posted_and_the_debt_goes_without_an_error() {
    let mut world = World::new("short");
    let jira = Jira::default();
    let session = world.session("PRJ-2", Kind::Build, &["10:00", "10:00"]);
    world.end(&session);

    Worked::of(&world.state_dir).pay(&mut world.conn, &jira.board());

    assert_eq!(jira.posted(), []);
    assert_eq!(world.owed(), Vec::<String>::new());
    assert_eq!(world.open_errors().len(), 0);
}

#[test]
fn a_debt_of_30_days_and_a_second_is_dropped_and_its_failed_post_says_to_log_it_by_hand() {
    let mut world = World::new("lapsed");
    let jira = Jira::default();
    jira.fail("PRJ-2", away());
    let session = world.session("PRJ-2", Kind::Build, &FIVE_MINUTES);
    world.end(&session);
    Worked::of(&world.state_dir).pay(&mut world.conn, &jira.board());
    assert_eq!(world.open_errors().len(), 1);
    let now = clock::now();
    world.age(&session, now - 30 * clock::DAY - 1);

    Worked::of(&world.state_dir).drop_lapsed(&mut world.conn, now);

    assert_eq!(world.owed(), Vec::<String>::new());
    let rows = world.open_errors();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].fix_hint.as_deref(),
        Some("Log it by hand: ticket-workflow jira worklog PRJ-2 <time>")
    );
}

#[test]
fn a_dropped_debt_that_never_failed_leaves_no_error() {
    let mut world = World::new("never-failed");
    let session = world.session("PRJ-2", Kind::Build, &FIVE_MINUTES);
    world.end(&session);
    let now = clock::now();
    world.age(&session, now - 31 * clock::DAY);

    Worked::of(&world.state_dir).drop_lapsed(&mut world.conn, now);

    assert_eq!(world.owed(), Vec::<String>::new());
    assert_eq!(world.open_errors().len(), 0);
}

#[test]
fn a_debt_of_29_days_is_kept_and_paid() {
    let mut world = World::new("recent");
    let jira = Jira::default();
    let session = world.session("PRJ-2", Kind::Build, &FIVE_MINUTES);
    world.end(&session);
    let now = clock::now();
    world.age(&session, now - 29 * clock::DAY);

    Worked::of(&world.state_dir).drop_lapsed(&mut world.conn, now);
    Worked::of(&world.state_dir).pay(&mut world.conn, &jira.board());

    assert_eq!(jira.posted(), [("PRJ-2".to_string(), 300)]);
}

#[test]
fn a_renamed_session_is_paid_once_under_its_new_name() {
    let mut world = World::new("renamed");
    let jira = Jira::default();
    jira.fail("PRJ-2", away());
    let session = world.session("PRJ-2", Kind::Build, &FIVE_MINUTES);
    world.end(&session);
    Worked::of(&world.state_dir).pay(&mut world.conn, &jira.board());
    jira.mend();
    let new = "PRJ-2-payments-build".parse::<SessionId>().unwrap();
    Record::rename(&mut world.conn, &session.id, &new).unwrap();

    Worked::of(&world.state_dir).pay(&mut world.conn, &jira.board());
    Worked::of(&world.state_dir).pay(&mut world.conn, &jira.board());

    assert_eq!(jira.posted(), [("PRJ-2".to_string(), 300)]);
    assert_eq!(world.owed(), Vec::<String>::new());
}

#[test]
fn a_failed_connection_stops_the_payment_of_this_check_and_keeps_every_debt() {
    let mut world = World::new("away");
    let jira = Jira::default();
    jira.fail("PRJ-2", away());
    for key in ["PRJ-2", "PRJ-3", "PRJ-4"] {
        let session = world.session(key, Kind::Build, &FIVE_MINUTES);
        world.end(&session);
    }

    Worked::of(&world.state_dir).pay(&mut world.conn, &jira.board());

    assert_eq!(jira.reads(), 1);
    assert_eq!(world.owed().len(), 3);
}

#[test]
fn a_record_that_cannot_be_read_keeps_its_debt() {
    let mut world = World::new("unreadable");
    let jira = Jira::default();
    let session = world.session("PRJ-2", Kind::Build, &FIVE_MINUTES);
    world.end(&session);
    world.break_record(&session);

    let ((), lines) = log::captured(|| {
        Worked::of(&world.state_dir).pay(&mut world.conn, &jira.board());
    });

    assert_eq!(world.owed().len(), 1);
    assert_eq!(jira.posted(), []);
    assert_eq!(lines.len(), 1);
    assert!(lines[0]
        .starts_with("PRJ-2-orders-build: its record could not be read, its time stays owed: "));
}

#[test]
fn a_record_that_cannot_be_read_does_not_hold_back_the_other_debts() {
    let mut world = World::new("unreadable-first");
    let jira = Jira::default();
    let first = world.session("PRJ-2", Kind::Build, &FIVE_MINUTES);
    let second = world.session("PRJ-3", Kind::Build, &FIVE_MINUTES);
    world.end(&first);
    world.end(&second);
    let now = clock::now();
    world.age(&first, now - 60);
    world.age(&second, now);
    world.break_record(&first);

    Worked::of(&world.state_dir).pay(&mut world.conn, &jira.board());

    assert_eq!(world.owed(), ["PRJ-2-orders-build"]);
    assert_eq!(jira.posted(), [("PRJ-3".to_string(), 300)]);
}

#[test]
fn a_debt_whose_session_is_gone_is_cleared() {
    let mut world = World::new("no-session");
    let jira = Jira::default();
    let session = world.session("PRJ-2", Kind::Build, &FIVE_MINUTES);
    world.end(&session);
    let id = session.id.as_str();
    world
        .conn
        .write(|tx| tx.exec("DELETE FROM sessions WHERE id = ?1", [id]))
        .unwrap();
    assert_eq!(world.owed().len(), 1);

    Worked::of(&world.state_dir).pay(&mut world.conn, &jira.board());

    assert_eq!(jira.reads(), 0);
    assert_eq!(world.owed(), Vec::<String>::new());
}

#[test]
fn a_ticket_jira_refuses_does_not_hold_back_the_others() {
    let mut world = World::new("refused");
    let jira = Jira::default();
    jira.fail("PRJ-2", gone());
    for key in ["PRJ-2", "PRJ-3", "PRJ-4"] {
        let session = world.session(key, Kind::Build, &FIVE_MINUTES);
        world.end(&session);
    }

    Worked::of(&world.state_dir).pay(&mut world.conn, &jira.board());

    assert_eq!(
        jira.posted(),
        [("PRJ-3".to_string(), 300), ("PRJ-4".to_string(), 300)]
    );
    assert_eq!(world.owed(), ["PRJ-2-orders-build"]);
}

#[test]
fn a_debt_whose_conversation_is_gone_is_cleared() {
    let mut world = World::new("no-conversation");
    let jira = Jira::default();
    let session = world.session("PRJ-2", Kind::Build, &FIVE_MINUTES);
    world.end(&session);
    std::fs::remove_dir_all(world.root.join("claude")).unwrap();

    Worked::of(&world.state_dir).pay(&mut world.conn, &jira.board());

    assert_eq!(jira.reads(), 0);
    assert_eq!(world.owed(), Vec::<String>::new());
}

#[test]
fn time_before_and_after_clear_are_both_logged_once() {
    use prw_core::programs::MockPrograms;
    use prw_core::sessions::MockSessions;

    let mut world = World::new("clear-worked");
    let jira = Jira::default();
    let session = world.session("PRJ-2", Kind::Build, &FIVE_MINUTES);
    let slug: String = session
        .folder
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let logs = world.root.join("claude").join("projects").join(slug);
    let new_lines: String = ["10:10", "10:15"]
        .iter()
        .map(|at| {
            let entry = serde_json::json!({"type": "user", "timestamp": format!("2026-11-04T{at}:00.000Z"), "message": {"content": "go"}});
            entry.to_string() + "\n"
        })
        .collect();
    std::fs::write(logs.join("conv-2.jsonl"), new_lines).unwrap();

    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());
    let event =
        crate::event::Event::of(&world.state_dir, &sessions, &programs, session.id.as_str());
    event
        .apply(
            "end",
            &serde_json::json!({"session_id": "conv-1", "reason": "clear"}).to_string(),
        )
        .unwrap();
    event
        .apply(
            "start",
            &serde_json::json!({"session_id": "conv-2", "source": "clear"}).to_string(),
        )
        .unwrap();

    world.end(&session);
    Worked::of(&world.state_dir).pay(&mut world.conn, &jira.board());
    Worked::of(&world.state_dir).pay(&mut world.conn, &jira.board());

    assert_eq!(
        jira.posted(),
        [("PRJ-2".to_string(), 300), ("PRJ-2".to_string(), 300)]
    );
    assert_eq!(world.owed(), Vec::<String>::new());
}

#[test]
fn kept_worklog_mark_stores_only_upto() {
    let mut world = World::new("mark-shape");
    let jira = Jira::default();
    let session = world.session("PRJ-2", Kind::Build, &FIVE_MINUTES);
    world.end(&session);

    Worked::of(&world.state_dir).pay(&mut world.conn, &jira.board());

    let name = format!("{}:PRJ-2", session.id);
    let raw = Keep::on(&world.conn)
        .note_get(NOTE, &name)
        .unwrap()
        .expect("worklog mark");
    let expected = clock::parse("2026-11-04T10:05:00Z").unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&raw).unwrap(),
        serde_json::json!({"upto": expected})
    );
}

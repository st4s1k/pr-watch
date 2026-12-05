use std::path::PathBuf;

use mockall::predicate::{eq, function};
use prw_core::door::Call;
use prw_core::programs::MockPrograms;
use prw_core::session::{ClientError, Kind};
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_core::store;
use prw_core::table::Registry;

use super::*;
use crate::flow::TABLE;
use crate::step::Step;

fn setup(name: &str, events: &[&str]) -> (PathBuf, StateDir, Connection, Registry) {
    let path = std::env::temp_dir().join(format!("prw-parts-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    for event in events {
        Call {
            tbl: TABLE,
            key: "PRJ-1",
            event,
            by: if *event == "build_it" || *event == "stop" {
                "you"
            } else {
                "session:p"
            },
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000_000)
        .unwrap();
    }
    let part = Record {
        id: "PRJ-1-billing-build".into(),
        kind: Kind::Build,
        key: unit("PRJ-1", "billing"),
        host: "PRJ-1-billing-build".into(),
        ..Record::default()
    };
    Record::claim(&mut conn, &part, false).unwrap();
    (path, dir, conn, reg)
}

#[test]
fn tell_parts_sends_build_it_once_when_the_ticket_is_building() {
    let (path, dir, mut conn, _reg) = setup("tell", &["plan", "written", "build_it"]);
    let mut sessions = MockSessions::new();
    sessions
        .expect_send()
        .times(1)
        .with(
            eq("PRJ-1-billing-build"),
            function(|text: &str| text.contains("Build it:")),
        )
        .returning(|_, _| Ok(()));
    let programs = MockPrograms::new();
    let parts = Parts {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
    };

    let first = parts.tell_parts(&mut conn);
    assert_eq!(first, vec!["PRJ-1: Build it: its part in billing was told"]);
    let second = parts.tell_parts(&mut conn);
    assert!(second.is_empty(), "told once: {second:?}");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn end_parts_closes_a_part_session_when_its_ticket_stopped() {
    let (path, dir, mut conn, _reg) = setup("end", &["plan", "stop"]);
    let mut sessions = MockSessions::new();
    sessions
        .expect_end()
        .times(1)
        .with(eq("PRJ-1-billing-build"))
        .returning(|_| Ok(()));
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.into())));
    let mut programs = MockPrograms::new();
    programs.expect_find().returning(|_| None);
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    let parts = Parts {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
    };

    let lines = parts.end_parts(&mut conn);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("PRJ-1: its part in billing ended"),
        "{lines:?}"
    );
    assert_eq!(
        Record::get(&conn, "PRJ-1-billing-build")
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

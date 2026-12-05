use super::*;

#[test]
fn a_subtask_says_its_place_before_and_after_the_press() {
    assert_eq!(
        turn(1, None, false, None),
        json!({"place": "1st", "text": "Starts first, with the story"})
    );
    assert_eq!(
        turn(2, None, false, Some("S-1")),
        json!({"place": "2nd", "text": "Waits for S-1"})
    );
    assert_eq!(
        turn(2, Some("waits"), true, Some("S-1")),
        json!({"place": "next", "text": "Starts when S-1's PR opens"})
    );
    assert_eq!(
        turn(3, Some("waits"), false, Some("S-2")),
        json!({"place": "3rd", "text": "Waits for S-2"})
    );
    assert_eq!(turn(1, Some("plan"), false, None)["text"], "");
}

#[test]
fn build_it_off_a_ready_plan_is_refused_and_moves_nothing() {
    use crate::flow::TABLE;
    use crate::step::Step;
    use prw_core::chat::Chat;
    use prw_core::door::{self, Call};
    use prw_core::programs::MockPrograms;
    use prw_core::sessions::MockSessions;
    use prw_core::state::table_of;
    use prw_core::store;

    let path = std::env::temp_dir().join(format!("prw-build-it-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let dir = StateDir::new(path);
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    for event in ["plan", "written"] {
        let call = Call {
            tbl: TABLE,
            key: "PRJ-1",
            event,
            by: "session:PRJ-1-plan",
            version: None,
            why: Some(event),
            job_kind: None,
        };
        call.send(&mut conn, &reg, 1).unwrap();
    }
    let kept = |conn: &Connection, key: &str| door::Kept::read(conn, TABLE, key).unwrap();
    assert_eq!(kept(&conn, "PRJ-1").unwrap().state, "plan_ready");
    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let press = StoryStart {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        reg: &reg,
        now: 2,
    };
    let said = |conn: &mut Connection, key: &str| {
        press
            .build_it(conn, key, &Value::Null)
            .map_err(|why| why.to_string())
    };

    assert_eq!(
        said(&mut conn, "PRJ-1"),
        Ok("PRJ-1: building; no session of PR Watch's is on it to go on".into())
    );
    let built = kept(&conn, "PRJ-1").unwrap();
    assert_eq!(
        said(&mut conn, "PRJ-1"),
        Err("PRJ-1 is Building: Build it takes a plan that is ready".into())
    );
    let after = kept(&conn, "PRJ-1").unwrap();
    assert_eq!(after.state, "build");
    assert_eq!(after.version, built.version);
    assert!(!after.parked);
    let chat = Chat::find_open(&conn, &json!({"key": "PRJ-1"})).unwrap();
    let lines = Chat::messages(&conn, &chat.id, 0);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0]["text"], "Building it.");

    assert_eq!(
        said(&mut conn, "PRJ-2"),
        Err("PRJ-2 is not started: Build it takes a plan that is ready".into())
    );
    assert!(kept(&conn, "PRJ-2").is_none());
}

#[test]
fn stop_on_the_story_ends_the_chain() {
    use crate::flow::TABLE;
    use crate::step::Step;
    use mockall::predicate::eq;
    use prw_core::door::{self, Call};
    use prw_core::programs::MockPrograms;
    use prw_core::session::{ClientError, Kind};
    use prw_core::sessions::MockSessions;
    use prw_core::state::table_of;
    use prw_core::store;
    use prw_sessions::record::Record;

    let path = std::env::temp_dir().join(format!("prw-story-stop-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    Read::keep(
        &mut conn,
        &json!({"rows": [
            {"key": "PRJ-11", "mine": true, "category": "indeterminate", "components": []},
            {"key": "PRJ-12", "mine": true, "subtask": true, "category": "new", "components": [], "parent": {"key": "PRJ-11"}},
            {"key": "PRJ-13", "mine": true, "subtask": true, "category": "new", "components": [], "parent": {"key": "PRJ-11"}}
        ]}),
    );
    Call {
        tbl: TABLE,
        key: "PRJ-12",
        event: "read",
        by: "you",
        version: None,
        why: Some("started"),
        job_kind: None,
    }
    .send(&mut conn, &reg, 1)
    .unwrap();
    let live = Record {
        id: "PRJ-12-orders-plan".into(),
        kind: Kind::Plan,
        key: "PRJ-12".into(),
        host: "PRJ-12-orders-plan".into(),
        ..Record::default()
    };
    Record::claim(&mut conn, &live, false).unwrap();
    Ticket::of(&conn, "PRJ-13").wait(&mut conn, &reg, 1);

    let mut sessions = MockSessions::new();
    sessions
        .expect_end()
        .times(1)
        .with(eq("PRJ-12-orders-plan"))
        .returning(|_| Ok(()));
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.into())));
    let mut programs = MockPrograms::new();
    programs.expect_find().returning(|_| None);
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));

    let said = StoryStart {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        reg: &reg,
        now: 2,
    }
    .stop(&mut conn, "PRJ-11", &Value::Null)
    .unwrap();

    assert_eq!(said, "PRJ-11: stopped, 2 subtask(s)");
    assert_eq!(
        door::Kept::read(&conn, TABLE, "PRJ-12")
            .unwrap()
            .unwrap()
            .state,
        "stopped"
    );
    assert!(door::Kept::read(&conn, TABLE, "PRJ-13").unwrap().is_none());
    assert_eq!(
        Record::get(&conn, "PRJ-12-orders-plan")
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

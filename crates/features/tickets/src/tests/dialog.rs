use mockall::predicate::eq;
use prw_core::session::Kind;
use prw_core::sessions::MockSessions;
use prw_store::store;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::*;

const KEY: &str = "PRJ-2121";
const SESSION: &str = "PRJ-2121-orders-plan";
const CLAUDE: &str = "claude-dialog-2121";

fn asking(id: &str, multi: bool) -> String {
    json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": id, "name": "AskUserQuestion",
        "input": {"questions": [{"question": "Which branch should the PR target?", "header": "Base",
            "multiSelect": multi, "options": [{"label": "main"}, {"label": "release/2.4"}]}]}}]}})
    .to_string()
}

fn answered(id: &str) -> String {
    json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": "main"}]}})
        .to_string()
}

fn choice(id: &str, question: u32, choice: &Value) -> Value {
    json!({"key": KEY, "id": id, "question": question, "choice": choice})
}

#[test]
fn a_click_on_a_choice_of_the_dialog_presses_its_keys_in_the_window() {
    let path = std::env::temp_dir().join(format!("prw-dialog-choose-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let projects = path.join("claude/projects/acme");
    std::fs::create_dir_all(&projects).unwrap();
    std::env::set_var("HOME", &path);
    std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let record = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse(KEY),
        host: Some(SESSION.parse().unwrap()),
        conversation: CLAUDE.parse().ok(),
        ..Record::new(SESSION.parse().unwrap())
    };
    Record::claim(&mut conn, &record, false).unwrap();
    let log = projects.join(format!("{CLAUDE}.jsonl"));

    assert_eq!(Dialog::of(&conn, KEY), None);
    let mut no_press = MockSessions::new();
    no_press.expect_press().times(0);
    assert!(Dialog::choose(&no_press, &mut conn, KEY, &choice("toolu_1", 0, &json!(1))).is_err());

    std::fs::write(&log, asking("toolu_1", false) + "\n").unwrap();
    let dialog = Dialog::of(&conn, KEY).unwrap();
    assert_eq!(dialog["id"], "toolu_1", "{dialog}");
    assert_eq!(dialog["text"], "Which branch should the PR target?");
    assert_eq!(dialog["choices"], json!(["main", "release/2.4"]));
    assert_eq!((&dialog["n"], &dialog["of"]), (&json!(0), &json!(1)));
    assert_eq!(dialog["multi"], false);

    for body in [
        choice("toolu_9", 0, &json!(1)),
        choice("toolu_1", 3, &json!(1)),
        choice("toolu_1", 0, &json!(2)),
        choice("toolu_1", 0, &json!("1")),
    ] {
        assert!(
            Dialog::choose(&no_press, &mut conn, KEY, &body).is_err(),
            "{body}"
        );
    }

    let mut sessions = MockSessions::new();
    let sid: prw_types::SessionId = SESSION.parse().unwrap();
    sessions
        .expect_press()
        .times(1)
        .with(eq(sid), eq(&b"\x1b[B\r"[..]))
        .returning(|_, _| Ok(()));
    let said = Dialog::choose(&sessions, &mut conn, KEY, &choice("toolu_1", 0, &json!(1))).unwrap();
    assert_eq!(said, format!("{KEY}: release/2.4"));
    assert_eq!(Dialog::of(&conn, KEY), None);
    assert!(Dialog::choose(&no_press, &mut conn, KEY, &choice("toolu_1", 0, &json!(0))).is_err());

    let lines = [
        asking("toolu_1", false),
        answered("toolu_1"),
        asking("toolu_2", true),
    ];
    std::fs::write(&log, lines.join("\n") + "\n").unwrap();
    assert_eq!(Dialog::of(&conn, KEY).unwrap()["multi"], true);
    let err = Dialog::choose(&no_press, &mut conn, KEY, &choice("toolu_2", 0, &json!(0)))
        .unwrap_err()
        .to_string();
    assert!(err.contains("window"), "{err}");

    prw_store::testhelp::TestDb::rename_table(&dir.db(), "sessions", "sessions_gone").unwrap();
    let err = Dialog::choose(&no_press, &mut conn, KEY, &choice("toolu_2", 0, &json!(0)))
        .unwrap_err()
        .to_string();
    assert!(err.contains("sessions could not be read"), "{err}");
    assert_eq!(Dialog::of(&conn, KEY), None);

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn dialog_shows_for_a_live_reopened_plan_when_an_old_build_ended() {
    let path = std::env::temp_dir().join(format!("prw-dialog-reopen-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let projects = path.join("claude/projects/acme");
    std::fs::create_dir_all(&projects).unwrap();
    std::env::set_var("HOME", &path);
    std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = prw_store::registry::Registry::default();
    crate::register(&mut reg);

    let old_sid: prw_types::SessionId = "PRJ-2121-orders-build".parse().unwrap();
    let old_build = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse(KEY),
        host: Some(old_sid.clone()),
        began: 200,
        since: 200,
        ..Record::new(old_sid.clone())
    };
    Record::claim(&mut conn, &old_build, false).unwrap();
    Record::set_state(&mut conn, &old_sid, prw_sessions::Session::Ended).unwrap();

    for (event, by, t) in [
        ("plan", "session:p", 100),
        ("written", "session:p", 110),
        ("build_it", "you", 120),
        ("test", "session:b", 130),
        ("pr_opened", "session:b", 140),
        ("merged", "check", 150),
        ("delivered", "session:b", 155),
        ("in_jira", "check", 160),
        ("reopened", "check", 900),
    ] {
        prw_store::door::Call {
            tbl: crate::flow::TABLE,
            key: KEY,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, t)
        .unwrap();
    }

    let new_sid: prw_types::SessionId = SESSION.parse().unwrap();
    let new_plan = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse(KEY),
        host: Some(new_sid.clone()),
        conversation: CLAUDE.parse().ok(),
        began: 1000,
        since: 1000,
        ..Record::new(new_sid)
    };
    Record::claim(&mut conn, &new_plan, false).unwrap();
    std::fs::write(
        projects.join(format!("{CLAUDE}.jsonl")),
        asking("toolu_reopen", false) + "\n",
    )
    .unwrap();

    let dialog = Dialog::of(&conn, KEY).expect("dialog for live new plan");
    assert_eq!(dialog["id"], "toolu_reopen");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

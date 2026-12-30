use prw_core::log;
use prw_core::session::Kind;
use prw_store::store;
use prw_store::testhelp::TestDb;
use prw_types::fresh_dir;
use serde_json::json;

use super::*;
use crate::sessionkey::SessionKey;

const KEPT: &str = "ORD-5\nORD-6\n";

fn a_build(conn: &mut Db, state_dir: &StateDir, id: &str, ticket: &str, kept: &str) -> PathBuf {
    let record = Record {
        kind: Kind::Build,
        key: SessionKey::parse(ticket),
        ..Record::new(id.parse().unwrap())
    };
    Record::claim(conn, &record, false).unwrap();
    let file = state_dir.session_keys(&record.id);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, kept).unwrap();
    file
}

fn family() -> Value {
    json!({"rows": [
        {"key": "ORD-5", "parent": null},
        {"key": "ORD-6", "subtask": true, "parent": {"key": "ORD-5"}},
    ]})
}

#[test]
fn sessions_that_cannot_be_read_keep_their_tickets() {
    let state_dir = StateDir::from(fresh_dir("prw-keys-unread"));
    let mut conn = store::open(&state_dir.db()).unwrap();
    let live = a_build(&mut conn, &state_dir, "build-ord-5", "ORD-5", KEPT);
    TestDb::rename_table(&state_dir.db(), "sessions", "sessions_gone").unwrap();
    let keys = Keys {
        state_dir: &state_dir,
        conn: &conn,
    };

    let ((), lines) = log::captured(|| keys.renew(&family()));

    assert_eq!(fs::read_to_string(live).unwrap(), KEPT);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("no such table"), "{lines:?}");
    drop(fs::remove_dir_all(&*state_dir));
}

#[test]
fn the_tickets_of_an_ended_session_go_and_those_of_a_live_one_stay() {
    let state_dir = StateDir::from(fresh_dir("prw-keys-sweep"));
    let mut conn = store::open(&state_dir.db()).unwrap();
    let live = a_build(&mut conn, &state_dir, "build-ord-5", "ORD-5", KEPT);
    let ended = a_build(&mut conn, &state_dir, "build-ord-9", "ORD-9", "ORD-9\n");
    Record::end_as(&mut conn, &"build-ord-9".parse().unwrap(), "done").unwrap();

    Keys {
        state_dir: &state_dir,
        conn: &conn,
    }
    .renew(&family());

    assert!(!ended.exists());
    assert_eq!(fs::read_to_string(live).unwrap(), KEPT);
    drop(fs::remove_dir_all(&*state_dir));
}

#[test]
fn a_ticket_is_followed_by_its_story_and_the_subtasks_of_both_and_by_no_other_row() {
    let data = json!({
        "rows": [
            {"key": "ORD-5", "parent": null},
            {"key": "ORD-6", "subtask": true, "parent": {"key": "ORD-5"}},
        ],
        "family": [
            {"key": "ORD-7", "subtask": true, "parent": {"key": "ORD-5"}},
            {"key": "ORD-8", "subtask": true, "parent": {"key": "ORD-9"}},
        ],
    });
    assert_eq!(Keys::keys_of("ORD-5", &data), ["ORD-5", "ORD-6", "ORD-7"]);
    assert_eq!(Keys::keys_of("ORD-6", &data), ["ORD-6", "ORD-5", "ORD-7"]);
    assert_eq!(Keys::keys_of("ORD-8", &data), ["ORD-8", "ORD-9"]);
    assert_eq!(
        Keys::keys_of("ORD-8", &json!(null)),
        ["ORD-8"],
        "no read kept"
    );
}

#[test]
fn a_task_under_an_epic_leaves_the_epic_and_its_other_tasks_out() {
    let data = json!({
        "rows": [
            {"key": "ORD-1", "subtask": false, "parent": {"key": "ORD-100"}},
            {"key": "ORD-2", "subtask": false, "parent": {"key": "ORD-100"}},
        ],
    });
    assert_eq!(Keys::keys_of("ORD-1", &data), ["ORD-1"]);
}

#[cfg(unix)]
#[test]
fn session_keys_are_written_with_private_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let root = fresh_dir("prw-keys-private-perms");
    let state_dir = StateDir::new(root.join("state"));
    let conn = store::open(&state_dir.db()).unwrap();
    let record = Record {
        kind: Kind::Build,
        key: SessionKey::parse("ORD-5"),
        ..Record::new("build-ord-5".parse().unwrap())
    };

    Keys {
        state_dir: &state_dir,
        conn: &conn,
    }
    .at_launch(&record);

    let file = state_dir.session_keys(&record.id);
    assert_eq!(
        fs::metadata(file.parent().unwrap())
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    assert_eq!(
        fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let _ = fs::remove_dir_all(&root);
}

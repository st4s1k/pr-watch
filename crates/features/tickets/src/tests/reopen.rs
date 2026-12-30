use std::sync::Arc;

use prw_types::fresh_dir;
use serde_json::json;

use super::*;
use crate::runparts::{keep_unread_session, programs_with_claude, sessions_starting, RunParts};

fn start_beside(name: &str, unread_of: &str, starts: usize) -> Result<String, Error> {
    let path = fresh_dir(&format!("prw-reopen-{name}"));
    let dir = StateDir::new(&path);
    let folder = path.join("checkout");
    std::fs::create_dir_all(folder.join(".git")).unwrap();
    let skill = dir.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
    std::env::set_var("HOME", &path);
    let mut conn = prw_store::store::open(&dir.db()).unwrap();
    Read::keep(
        &mut conn,
        Arc::new(json!({"rows": [{"key": "ORD-5", "title": "Fix it", "mine": true}]})),
    );
    Work {
        repo: "orders".into(),
        folder: folder.display().to_string(),
        branch: "ORD-5-fix".into(),
    }
    .keep(&mut conn, "ORD-5")
    .unwrap();
    keep_unread_session(&conn, &format!("{unread_of}-unread"), unread_of);
    let parts = RunParts {
        sessions: sessions_starting(starts, || Ok(())),
        programs: programs_with_claude(),
        ..RunParts::new()
    };

    let said = Reopen {
        state_dir: &dir,
        key: "ORD-5",
    }
    .start_in(&Direct::on(&mut conn), &parts.run(&dir, None));

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    said
}

#[test]
fn a_fix_does_not_start_beside_a_session_that_cannot_be_read() {
    let said = start_beside("own-unread", "ORD-5", 0);
    assert!(
        said.as_ref()
            .is_err_and(|why| why.to_string().contains("ORD-5-unread")),
        "{said:?}"
    );
}

#[test]
fn a_damaged_session_of_another_ticket_leaves_the_start_alone() {
    let said = start_beside("other-unread", "ORD-9", 1);
    assert_eq!(said.unwrap(), "ORD-5: started, session ORD-5-orders-plan");
}

#[test]
fn the_fix_branch_counts_up() {
    assert_eq!(Reopen::next_fix("PRJ-1"), "PRJ-1-fix");
    assert_eq!(Reopen::next_fix("PRJ-1-fix"), "PRJ-1-fix-2");
    assert_eq!(Reopen::next_fix("PRJ-1-fix-2"), "PRJ-1-fix-3");
}

#[test]
fn restart_keeps_the_fix_branch_while_the_steps_cannot_be_read() {
    let mut conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    prw_store::keep::Keep::on(&conn)
        .note_put("ticket-steps", "PRJ-4", r#"{"done":true}"#)
        .unwrap();
    prw_store::testhelp::TestDb::hide_note(&conn, "ticket-steps", "PRJ-4").unwrap();

    let said = Reopen {
        state_dir: &StateDir::new("/nowhere"),
        key: "PRJ-4",
    }
    .restart(&mut conn);

    assert!(
        said.as_ref().is_err_and(|why| why
            .to_string()
            .starts_with("the Done on its old steps was not cleared: ")),
        "{said:?}"
    );
    assert_eq!(Work::of(&conn, "PRJ-4").unwrap().branch, "PRJ-4-fix");
}

#[test]
fn restart_drops_this_tickets_part_notes_and_keeps_other_tickets_notes() {
    let mut conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let keep = prw_store::keep::Keep::on(&conn);
    keep.note_put(
        "ticket-part",
        "PRJ-4@payments",
        r#"{"built":true,"ended":""}"#,
    )
    .unwrap();
    keep.note_put(
        "ticket-part",
        "PRJ-40@payments",
        r#"{"built":true,"ended":""}"#,
    )
    .unwrap();

    Reopen {
        state_dir: &StateDir::new("/nowhere"),
        key: "PRJ-4",
    }
    .restart(&mut conn)
    .unwrap();

    let keep = prw_store::keep::Keep::on(&conn);
    assert_eq!(
        keep.note_get("ticket-part", "PRJ-4@payments").unwrap(),
        None
    );
    assert!(keep
        .note_get("ticket-part", "PRJ-40@payments")
        .unwrap()
        .is_some());
}

#[test]
fn restart_drops_a_part_note_that_cannot_be_read() {
    use prw_store::testhelp::TestDb;

    let mut conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    prw_store::keep::Keep::on(&conn)
        .note_put("ticket-part", "PRJ-4@payments", r#"{"built":true}"#)
        .unwrap();
    TestDb::hide_note(&conn, "ticket-part", "PRJ-4@payments").unwrap();

    Reopen {
        state_dir: &StateDir::new("/nowhere"),
        key: "PRJ-4",
    }
    .restart(&mut conn)
    .unwrap();

    assert_eq!(
        prw_store::keep::Keep::on(&conn)
            .note_get("ticket-part", "PRJ-4@payments")
            .unwrap(),
        None
    );
}

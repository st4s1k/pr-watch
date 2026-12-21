use std::fs;
use std::sync::Arc;

use prw_core::jira::metadata::StatusSpec;
use prw_core::jira::Fail;
use prw_core::ticketboard::MockTicketBoard;
use prw_store::store;

use super::*;

#[test]
fn categories_kept() {
    let conn = store::open(std::path::Path::new(":memory:")).unwrap();
    let found = json!({"cats": {"Closed": "done"}, "ids": {}});
    keep::Keep::on(&conn)
        .serve_put(KEY, &found.to_string())
        .unwrap();
    assert_eq!(Statuses::categories(&conn)["Closed"], "done");
}

#[test]
fn the_line_under_the_lists_says_what_was_read_and_when_or_why_there_is_nothing_yet() {
    let one = ["ABC".to_string()];
    let (line, error) = Statuses::words("09:00", &one, "");
    assert_eq!(line, "Statuses read from Jira, project ABC, at 09:00.");
    assert_eq!(error, "");
    let (line, _) = Statuses::words("", &[], "");
    assert_eq!(
        line,
        "PR Watch knows no Jira project yet. The lists fill once My tickets shows a ticket of yours."
    );
    let (line, _) = Statuses::words("", &one, "");
    assert_eq!(line, "Statuses not read from Jira yet.");
}

#[test]
fn a_failed_read_says_why_and_whether_the_lists_keep_the_last_read() {
    let (_, error) = Statuses::words("09:00", &[], "401");
    assert_eq!(
        error,
        "The read from Jira failed: 401. The lists keep the last read."
    );
    let (_, error) = Statuses::words("", &[], "401");
    assert_eq!(error, "The read from Jira failed: 401.");
}

#[test]
fn the_kept_names_come_with_no_call_to_jira_and_none_before_a_read() {
    let conn = store::open(std::path::Path::new(":memory:")).unwrap();
    assert_eq!(Statuses::kept_names(&conn), Vec::<String>::new());
    let found = json!({"names": ["Open", "Done"], "cats": {}, "ids": {}});
    keep::Keep::on(&conn)
        .serve_put(KEY, &found.to_string())
        .unwrap();
    let names = Statuses::kept_names(&conn);
    assert_eq!(names.len(), 2);
    assert!(names.contains(&"Open".to_string()));
}

#[test]
fn shown_reads_project_statuses_caches_them_and_keeps_them_on_error() {
    let dir = std::env::temp_dir().join(format!("prw-statuses-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    fs::write(
        state_dir.config(),
        json!({"jira_site": "https://j.test"}).to_string(),
    )
    .unwrap();
    let mut conn = store::open(std::path::Path::new(":memory:")).unwrap();
    Read::keep(&mut conn, Arc::new(json!({"rows": [{"key": "PRJ-1"}]})));

    let mut board = MockTicketBoard::new();
    board.expect_project_statuses().returning(|project| {
        assert_eq!(project, "PRJ");
        Ok(vec![
            StatusSpec {
                id: "1".into(),
                name: "To Do".into(),
                category: "new".into(),
            },
            StatusSpec {
                id: "2".into(),
                name: "Done".into(),
                category: "done".into(),
            },
        ])
    });
    let first = Statuses {
        state_dir: &state_dir,
        board: Some(&board),
    }
    .shown(&mut conn, false);
    assert_eq!(first["names"], json!(["To Do", "Done"]));
    assert_eq!(first["error"], json!(""));

    let mut failing = MockTicketBoard::new();
    failing
        .expect_project_statuses()
        .returning(|_| Err(Fail::Refused("403".into())));
    let failed = Statuses {
        state_dir: &state_dir,
        board: Some(&failing),
    }
    .shown(&mut conn, true);
    assert_eq!(failed["names"], json!(["To Do", "Done"]));
    assert!(failed["error"].as_str().unwrap().contains("403"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_testing_read_a_day_later_leaves_the_statuses_row_whole() {
    let conn = store::open(std::path::Path::new(":memory:")).unwrap();
    let at = 1_000_000;
    let found = json!({
        "at": at,
        "site": "https://j.test",
        "projects": ["ABC"],
        "names": ["Open", "Done"],
        "ids": {"1": "Open"},
        "cats": {"Done": "done"},
    });
    keep::Keep::on(&conn)
        .serve_put(KEY, &found.to_string())
        .unwrap();
    let mut board = MockTicketBoard::new();
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_all_statuses().returning(|| {
        Ok(["Open", "Done", "Elsewhere"]
            .into_iter()
            .map(|name| StatusSpec {
                name: name.into(),
                ..StatusSpec::default()
            })
            .collect())
    });
    let dir = std::env::temp_dir().join(format!("prw-statuses-own-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let (_, put) = crate::testing::Testing::fetch(
        &state_dir,
        &crate::testing::Testing::kept(&conn),
        &board,
        at + 86_400 + 1,
    );
    crate::testing::Testing::keep(&conn, &put.unwrap());
    assert_eq!(Statuses::categories(&conn)["Done"], "done");
    assert!(!Statuses::kept_names(&conn).contains(&"Elsewhere".to_string()));
}

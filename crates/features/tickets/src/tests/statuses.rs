use super::*;

#[test]
fn categories_kept() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute("CREATE TABLE serve (name TEXT PRIMARY KEY, value TEXT)", [])
        .unwrap();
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
    let conn = Connection::open_in_memory().unwrap();
    conn.execute("CREATE TABLE serve (name TEXT PRIMARY KEY, value TEXT)", [])
        .unwrap();
    assert_eq!(Statuses::kept_names(&conn), Vec::<String>::new());
    let found = json!({"names": ["Open", "Done"], "cats": {}, "ids": {}});
    keep::Keep::on(&conn)
        .serve_put(KEY, &found.to_string())
        .unwrap();
    let names = Statuses::kept_names(&conn);
    assert_eq!(names.len(), 2);
    assert!(names.contains(&"Open".to_string()));
}

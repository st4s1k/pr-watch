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

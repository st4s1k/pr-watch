use super::*;

fn conn() -> Db {
    prw_store::store::open(std::path::Path::new(":memory:")).expect("an in-memory db")
}

fn asked(conn: &mut Db) -> Result<(Value, bool), AsksError> {
    let (what, why) = ("Add the line", "It is missing");
    Asks::ask(conn, "PRJ-1", "PRJ-1", what, why, "PRJ-1-plan", 1)
}

fn rows(conn: &Db) -> i64 {
    conn.as_rx()
        .query_row("SELECT COUNT(*) FROM ticket_asks", [], |row| row.get(0))
        .unwrap()
}

fn set_data(conn: &Db, data: &str) {
    let sql = format!("UPDATE ticket_asks SET data = {data}");
    conn.write(|tx| tx.exec(&sql, [])).unwrap();
}

#[test]
fn an_ask_is_not_written_a_second_time_while_the_asks_cannot_be_read() {
    let mut conn = conn();
    asked(&mut conn).unwrap();
    set_data(&conn, "CAST(data AS BLOB)");

    let why = asked(&mut conn).unwrap_err().to_string();
    assert!(why.starts_with("pr-watch.db: "), "{why}");
    assert_eq!(rows(&conn), 1);

    set_data(&conn, "CAST(data AS TEXT)");
    let (again, known) = asked(&mut conn).unwrap();
    assert!(known);
    assert_eq!(again["count"], 2);
}

#[test]
fn a_damaged_ask_counts_as_not_there() {
    let mut conn = conn();
    let (ask, _) = asked(&mut conn).unwrap();
    set_data(&conn, "'no json'");

    let id = ask["id"].as_str().unwrap();
    assert_eq!(Asks::get(&conn, id), None);
    let (_, known) = asked(&mut conn).unwrap();
    assert!(!known);
    assert_eq!(rows(&conn), 2);
}

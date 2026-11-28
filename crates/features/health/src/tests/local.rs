use super::*;

#[test]
fn an_errors_line_says_since_when_it_came_back() {
    let folder = std::env::temp_dir().join(format!("prw-health-{}", std::process::id()));
    let state_dir = StateDir::new(&folder);
    let now = clock::now();
    let back = now - 2 * clock::DAY;
    let conn = store::open(&state_dir.db()).unwrap();
    conn.execute(
        "INSERT INTO errors (id, key, source, severity, message, reporter, count, first_seen, last_seen, came_back_at) \
         VALUES ('e1', 'k', 'usage', 'warning', 'A read failed', 'prw', 2, ?1, ?2, ?3)",
        [now - 26 * clock::DAY, now, back],
    )
    .unwrap();
    let found = Local {
        state_dir: &state_dir,
    }
    .errors();
    drop(conn);
    fs::remove_dir_all(&folder).unwrap();
    assert_eq!(found[0].since, Some(back));
}

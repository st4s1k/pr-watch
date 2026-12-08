use super::*;
use prw_store::store;
use serde_json::json;

fn keys(conn: &Connection, pr: &str) -> Vec<String> {
    MergeAfter::of(conn, pr)
        .iter()
        .filter_map(|one| one["key"].as_str().map(String::from))
        .collect()
}

#[test]
fn a_key_is_kept_once_per_pr_and_clear_takes_only_that_prs_keys() {
    let mut conn = store::open(std::path::Path::new(":memory:")).unwrap();
    MergeAfter::add(&mut conn, "orders#219", "PRJ-9").unwrap();
    MergeAfter::add(&mut conn, "orders#219", "PRJ-9").unwrap();
    MergeAfter::add(&mut conn, "orders#219", "PRJ-10").unwrap();
    MergeAfter::add(&mut conn, "orders#2190", "PRJ-9").unwrap();
    assert_eq!(keys(&conn, "orders#219"), ["PRJ-10", "PRJ-9"]);
    assert_eq!(MergeAfter::all(&conn).len(), 3);
    MergeAfter::clear(&mut conn, "orders#219").unwrap();
    assert_eq!(keys(&conn, "orders#219"), Vec::<String>::new());
    assert_eq!(keys(&conn, "orders#2190"), ["PRJ-9"]);
}

#[test]
fn a_deployed_key_leaves_every_pr() {
    let mut conn = store::open(std::path::Path::new(":memory:")).unwrap();
    for pr in ["orders#219", "orders#220"] {
        MergeAfter::add(&mut conn, pr, "PRJ-9").unwrap();
    }
    MergeAfter::add(&mut conn, "orders#220", "PRJ-10").unwrap();
    MergeAfter::forget_everywhere(&mut conn, "PRJ-9").unwrap();
    assert_eq!(
        MergeAfter::all(&conn),
        [("orders#220".to_string(), "PRJ-10".to_string())]
    );
}

#[test]
fn the_checks_read_shows_beside_the_kept_key() {
    let mut conn = store::open(std::path::Path::new(":memory:")).unwrap();
    MergeAfter::add(&mut conn, "orders#219", "PRJ-9").unwrap();
    let read = json!({"status": "Testing", "url": "https://j.test/browse/PRJ-9"});
    MergeAfterRead::put(&mut conn, "PRJ-9", &read).unwrap();
    assert_eq!(
        MergeAfter::of(&conn, "orders#219"),
        [json!({"key": "PRJ-9", "status": "Testing", "url": "https://j.test/browse/PRJ-9"})]
    );
    MergeAfterRead::forget(&mut conn, "PRJ-9").unwrap();
    assert_eq!(
        MergeAfter::of(&conn, "orders#219"),
        [json!({"key": "PRJ-9", "status": "", "url": ""})]
    );
}

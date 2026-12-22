use super::*;
use prw_store::fold::Fold;
use prw_store::store;
use serde_json::json;

fn keys(conn: &Db, pr: &str) -> Vec<String> {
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

fn keep_pr(conn: &Db, key: &str, merged: bool) {
    let picture = Picture {
        key: key.to_string(),
        merged,
        ..Picture::default()
    };
    Keep::on(conn)
        .put_picture("pr", key, 100, &serde_json::to_string(&picture).unwrap())
        .unwrap();
}

#[test]
fn a_pr_that_got_a_new_short_name_still_shows_as_open_and_leaves_once_it_merged() {
    let mut conn = store::open(std::path::Path::new(":memory:")).unwrap();
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why)
             VALUES ('pr', 'orders#7', 'reviewing', 1, 100, 'app', 'seen')",
            [],
        )
    })
    .unwrap();
    keep_pr(&conn, "orders#7", false);
    MergeAfter::add(&mut conn, "billing#4", "orders#7").unwrap();

    assert!(Fold::run(&mut conn, "orders#7", "shop#7").unwrap());

    assert_eq!(
        MergeAfter::of(&conn, "billing#4"),
        [json!({"key": "shop #7", "status": "open", "url": ""})]
    );
    keep_pr(&conn, "shop#7", true);
    assert_eq!(MergeAfter::of(&conn, "billing#4"), Vec::<Value>::new());
}

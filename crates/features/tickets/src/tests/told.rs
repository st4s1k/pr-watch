use super::*;
use prw_core::session::Kind;
use prw_core::store;

fn world() -> (Connection, StateDir) {
    let dir = StateDir::new(std::env::temp_dir().join(format!("prw-told-{}", std::process::id())));
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let session = Record {
        id: "PRJ-1-plan".into(),
        kind: Kind::Plan,
        key: "PRJ-1".into(),
        host: "PRJ-1-plan".into(),
        ..Record::default()
    };
    Record::claim(&mut conn, &session, false).unwrap();
    (conn, dir)
}

#[test]
fn a_tell_that_fails_leaves_the_key_untold_for_the_next_check() {
    let (mut conn, dir) = world();
    let (ask, _) = Asks::ask(
        &mut conn,
        "PRJ-1",
        "PRJ-1",
        "Add the line",
        "It is missing",
        "PRJ-1-plan",
        1,
    )
    .unwrap();
    let id = ask["id"].as_str().unwrap();
    let created = Asks::edit(&mut conn, id, &[], |one| {
        one["state"] = json!("created");
        one["created"] = json!("PRJ-2");
    })
    .unwrap();

    Told::of(&dir, &mut conn).tell(&created);

    assert_eq!(
        Asks::get(&conn, id).unwrap()["told"],
        false,
        "no host answered, so the next check tries again"
    );
}

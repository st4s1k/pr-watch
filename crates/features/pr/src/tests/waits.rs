use super::*;

fn kept(conn: &Db, number: u32, branch: &str, base: &str) -> Picture {
    let picture = Picture {
        key: format!("orders#{number}"),
        mine: true,
        branch: branch.into(),
        base: base.into(),
        main: "main".into(),
        ..Picture::default()
    };
    keep::Keep::on(conn)
        .put_picture(
            PR,
            &picture.key,
            0,
            &serde_json::to_string(&picture).unwrap(),
        )
        .unwrap();
    picture
}

#[test]
fn a_hold_reaches_the_pr_above_and_no_pr_into_main_below_a_release() {
    let mut conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let mark = Mark {
        who: "Ann".into(),
        ..Mark::default()
    };
    let fix = kept(&conn, 1, "ORD-1", "main");
    let release = kept(&conn, 3, "main", "production");
    mark.put(&mut conn, &release.key).unwrap();
    assert_eq!(Held::of(&conn, &fix).unwrap(), None);
    let above = kept(&conn, 2, "ORD-2", "ORD-1");
    mark.put(&mut conn, &fix.key).unwrap();
    let held = Held::of(&conn, &above).unwrap().unwrap();
    assert_eq!(held.text, "held: waits for Ann");
}

fn subtasks_of_the_story(conn: &Db) {
    prw_store::claimed::Claims(conn)
        .keep_read(std::sync::Arc::new(serde_json::json!({
            "rows": [
                {"key": "ORD-5", "subtask": true, "parent": {"key": "ORD-1"}},
                {"key": "ORD-6", "subtask": true, "parent": {"key": "ORD-1"}},
                {"key": "ORD-7", "subtask": true, "parent": {"key": "ORD-1"}}
            ],
            "family": []
        })))
        .unwrap();
}

fn on_ticket(conn: &Db, number: u32, ticket: &str, mine: bool, merged: bool) -> Picture {
    let picture = Picture {
        key: format!("orders#{number}"),
        mine,
        merged,
        ticket: Some(ticket.parse().unwrap()),
        main: "main".into(),
        ..Picture::default()
    };
    keep::Keep::on(conn)
        .put_picture(
            PR,
            &picture.key,
            0,
            &serde_json::to_string(&picture).unwrap(),
        )
        .unwrap();
    picture
}

fn story_marked(conn: &Db) -> bool {
    keep::Keep::on(conn)
        .note_get(MARK, "ORD-1")
        .unwrap()
        .is_some()
}

fn story_with_your_merged_pr() -> (Db, Picture) {
    let mut conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    subtasks_of_the_story(&conn);
    let mark = Mark {
        who: "Ann".into(),
        ..Mark::default()
    };
    mark.put(&mut conn, "ORD-1").unwrap();
    let yours = on_ticket(&conn, 10, "ORD-5", true, true);
    (conn, yours)
}

#[test]
fn the_story_mark_goes_with_your_last_pr_while_a_teammates_pr_is_open() {
    let (mut conn, yours) = story_with_your_merged_pr();
    on_ticket(&conn, 11, "ORD-6", false, false);
    Mark::clear_closed(&mut conn, &yours).unwrap();
    assert!(!story_marked(&conn));
}

#[test]
fn the_story_mark_stays_while_another_pr_of_yours_is_open() {
    let (mut conn, yours) = story_with_your_merged_pr();
    on_ticket(&conn, 11, "ORD-6", false, false);
    on_ticket(&conn, 12, "ORD-7", true, false);
    Mark::clear_closed(&mut conn, &yours).unwrap();
    assert!(story_marked(&conn));
}

#[test]
fn the_story_mark_goes_with_your_last_pr() {
    let (mut conn, yours) = story_with_your_merged_pr();
    Mark::clear_closed(&mut conn, &yours).unwrap();
    assert!(!story_marked(&conn));
}

fn hold_after(other: &Picture) -> Option<String> {
    let mut conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let waiting = kept(&conn, 2, "ORD-2", "main");
    keep::Keep::on(&conn)
        .put_picture(PR, &other.key, 0, &serde_json::to_string(other).unwrap())
        .unwrap();
    Mark::put_after(&mut conn, &waiting.key, &other.key).unwrap();
    Held::of(&conn, &waiting).unwrap().map(|held| held.text)
}

fn waited_for() -> Picture {
    Picture {
        key: "orders#1".into(),
        ..Picture::default()
    }
}

#[test]
fn a_pr_waits_for_an_open_pr_to_merge() {
    assert_eq!(
        hold_after(&waited_for()).as_deref(),
        Some("held: waits for orders #1 to merge")
    );
}

#[test]
fn a_pr_that_merged_holds_the_pr_after_it_no_more() {
    let merged = Picture {
        merged: true,
        ..waited_for()
    };
    assert_eq!(hold_after(&merged), None);
}

#[test]
fn a_pr_that_closed_unmerged_still_holds_the_pr_after_it_and_says_so() {
    let closed = Picture {
        closed: true,
        ..waited_for()
    };
    assert_eq!(
        hold_after(&closed).as_deref(),
        Some("held: orders #1 closed unmerged")
    );
}

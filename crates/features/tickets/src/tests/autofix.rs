use std::path::PathBuf;

use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_store::store;
use prw_store::testhelp::TestDb;
use serde_json::json;

use super::*;
use prw_types::fresh_dir;

fn setup(name: &str, auto_full: bool) -> (PathBuf, StateDir, Db) {
    let path = fresh_dir(&format!("prw-autofix-{name}"));
    let dir = StateDir::new(&path);
    write_top(&dir, auto_full);
    let conn = store::open(&dir.db()).unwrap();
    (path, dir, conn)
}

fn write_top(dir: &StateDir, auto_full: bool) {
    std::fs::write(
        dir.config(),
        json!({"tickets": {"auto_full": auto_full}}).to_string(),
    )
    .unwrap();
}

fn keep_work(conn: &mut Db, key: &str) {
    Work {
        repo: "orders".into(),
        folder: String::new(),
        branch: String::new(),
    }
    .keep(conn, key)
    .unwrap();
}

fn put_open_pr(conn: &Db, pr_key: &str, ticket: &str) {
    let picture = Picture {
        mine: true,
        ticket: ticket.parse().ok(),
        ..Picture::default()
    };
    keep::Keep::on(conn)
        .put_picture(PR, pr_key, 1_000, &serde_json::to_string(&picture).unwrap())
        .unwrap();
}

fn switch_of(conn: &Db, pr_key: &str, name: &str) -> Option<bool> {
    keep::Keep::on(conn).switch(pr_key, name).unwrap()
}

#[test]
fn the_cards_fully_automatic_switch_sets_auto_fix_and_auto_push_of_its_prs() {
    let (path, dir, mut conn) = setup("card-switch", false);
    let auto = AutoFix { state_dir: &dir };

    let refused = AutoFix::flip(&mut conn, "PRJ-10", false).unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("no session of PR Watch's is on PRJ-10"),
        "{refused}"
    );

    keep_work(&mut conn, "PRJ-10");
    auto.start_choice(&mut conn, "PRJ-10", Some(false)).unwrap();
    put_open_pr(&conn, "orders#167", "PRJ-10");
    auto.switches(&mut conn);
    assert_eq!(switch_of(&conn, "orders#167", "auto_fix"), Some(false));
    assert_eq!(switch_of(&conn, "orders#167", "auto_push"), Some(false));

    let flipped = AutoFix::flip(&mut conn, "PRJ-10", true).unwrap();
    assert!(flipped.contains("Fully automatic on"), "{flipped}");
    assert_eq!(switch_of(&conn, "orders#167", "auto_fix"), Some(true));
    assert_eq!(switch_of(&conn, "orders#167", "auto_push"), Some(true));

    AutoFix::flip(&mut conn, "PRJ-10", false).unwrap();
    auto.switches(&mut conn);
    assert_eq!(switch_of(&conn, "orders#167", "auto_fix"), Some(false));
    assert_eq!(switch_of(&conn, "orders#167", "auto_push"), Some(false));

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_ticket_follows_the_top_fully_automatic_switch_until_its_own_choice_is_set() {
    let (path, dir, mut conn) = setup("follow-top", true);
    let auto = AutoFix { state_dir: &dir };

    for key in ["PRJ-10", "PRJ-11", "PRJ-12"] {
        keep_work(&mut conn, key);
    }
    auto.start_choice(&mut conn, "PRJ-10", None).unwrap();
    auto.start_choice(&mut conn, "PRJ-11", Some(false)).unwrap();
    auto.start_choice(&mut conn, "PRJ-12", Some(true)).unwrap();
    AutoFix::flip(&mut conn, "PRJ-12", true).unwrap();

    for (pr, key) in [
        ("orders#10", "PRJ-10"),
        ("orders#11", "PRJ-11"),
        ("orders#12", "PRJ-12"),
        ("orders#9", "PRJ-9"),
    ] {
        put_open_pr(&conn, pr, key);
    }

    auto.switches(&mut conn);
    for (pr, want) in [
        ("orders#10", Some(true)),
        ("orders#11", Some(false)),
        ("orders#12", Some(true)),
        ("orders#9", None),
    ] {
        for name in ["auto_fix", "auto_push"] {
            assert_eq!(switch_of(&conn, pr, name), want, "{pr} {name}");
        }
    }

    for (top, want_follow) in [(false, false), (true, true)] {
        write_top(&dir, top);
        auto.switches(&mut conn);
        for (pr, want) in [
            ("orders#10", Some(want_follow)),
            ("orders#11", Some(false)),
            ("orders#12", Some(true)),
            ("orders#9", None),
        ] {
            assert_eq!(
                switch_of(&conn, pr, "auto_fix"),
                want,
                "{pr} with top {top}"
            );
            assert_eq!(
                switch_of(&conn, pr, "auto_push"),
                want,
                "{pr} with top {top}"
            );
        }
    }

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_ticket_follows_the_top_switch_when_it_is_off_too() {
    let (path, dir, mut conn) = setup("top-off", false);
    let auto = AutoFix { state_dir: &dir };
    keep_work(&mut conn, "PRJ-10");
    put_open_pr(&conn, "orders#10", "PRJ-10");

    auto.switches(&mut conn);
    assert_eq!(switch_of(&conn, "orders#10", "auto_fix"), Some(false));
    assert_eq!(switch_of(&conn, "orders#10", "auto_push"), Some(false));

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_ticket_whose_own_choice_cannot_be_read_gets_no_switch() {
    let (path, dir, mut conn) = setup("own-unread", true);
    let auto = AutoFix { state_dir: &dir };
    keep_work(&mut conn, "PRJ-11");
    auto.start_choice(&mut conn, "PRJ-11", Some(false)).unwrap();
    auto.switches(&mut conn);
    put_open_pr(&conn, "orders#11", "PRJ-11");

    TestDb::hide_note(&conn, NOTE, "PRJ-11").unwrap();
    let lines = auto.switches(&mut conn);
    TestDb::show_note(&conn, NOTE, "PRJ-11").unwrap();

    for name in NAMES {
        assert_eq!(switch_of(&conn, "orders#11", name), None, "{name}");
    }
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with(
            "PRJ-11: no Auto-fix or Auto-push set: its Fully automatic choice could not be read: "
        ),
        "{lines:?}"
    );

    auto.switches(&mut conn);
    for name in NAMES {
        assert_eq!(switch_of(&conn, "orders#11", name), Some(false), "{name}");
    }

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_flip_of_the_top_switch_waits_until_every_choice_can_be_read() {
    let (path, dir, mut conn) = setup("flip-unread", true);
    let auto = AutoFix { state_dir: &dir };
    for (pr, key) in [("orders#10", "PRJ-10"), ("orders#11", "PRJ-11")] {
        keep_work(&mut conn, key);
        put_open_pr(&conn, pr, key);
    }
    auto.switches(&mut conn);
    AutoFix::flip(&mut conn, "PRJ-11", true).unwrap();

    write_top(&dir, false);
    for (kind, key) in [(NOTE, "PRJ-11"), (TOP, "all")] {
        TestDb::hide_note(&conn, kind, key).unwrap();
        auto.switches(&mut conn);
        TestDb::show_note(&conn, kind, key).unwrap();
        assert_eq!(switch_of(&conn, "orders#10", "auto_push"), Some(true));
        assert_eq!(switch_of(&conn, "orders#11", "auto_push"), Some(true));
    }

    auto.switches(&mut conn);
    assert_eq!(switch_of(&conn, "orders#10", "auto_push"), Some(false));
    assert_eq!(switch_of(&conn, "orders#11", "auto_push"), Some(true));

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_top_switch_turned_on_while_the_pull_requests_cannot_be_read_is_followed_at_the_next_check() {
    let (path, dir, mut conn) = setup("prs-unread", false);
    let auto = AutoFix { state_dir: &dir };
    keep_work(&mut conn, "PRJ-10");
    put_open_pr(&conn, "orders#10", "PRJ-10");
    auto.switches(&mut conn);
    let both = |conn: &Db| NAMES.map(|name| switch_of(conn, "orders#10", name));

    write_top(&dir, true);
    TestDb::rename_table(&dir.db(), "pictures", "pictures_gone").unwrap();
    let (lines, logged) = prw_core::log::captured(|| auto.switches(&mut conn));

    assert_eq!(lines, Vec::<String>::new());
    assert_eq!(both(&conn), [Some(false); 2]);
    assert_eq!(
        logged,
        ["setting Auto-fix and Auto-push of your tickets' PRs waits: the pull requests cannot be read: pr-watch.db: no such table: pictures"]
    );

    TestDb::rename_table(&dir.db(), "pictures_gone", "pictures").unwrap();
    auto.switches(&mut conn);
    assert_eq!(both(&conn), [Some(true); 2]);

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

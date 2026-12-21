use super::*;
use crate::engine::Ctx;
use crate::event::PrEvent;
use crate::picture::Thread;
use crate::request::PullRequest;
use serde_json::json;

#[test]
fn building_one_picture_takes_the_read_lock_once() {
    let path = std::env::temp_dir().join(format!("prw-look-lock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let state_dir = StateDir::new(path.clone());
    std::fs::write(state_dir.config(), json!({"me": "me"}).to_string()).unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    let settings = Settings::of(&state_dir);
    let key = "orders#5";
    let thread = |id: &str| Thread {
        id: id.into(),
        by: "ann".into(),
        ..Thread::default()
    };
    let stored = Picture {
        key: key.into(),
        mine: true,
        head: "aaaa001".parse().ok(),
        threads: vec![thread("t1"), thread("t2")],
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(PR, key, 1_000_000, &serde_json::to_string(&stored).unwrap())
        .unwrap();
    PullRequest::first_seen(
        &mut Ctx::new(&mut conn, &reg, &state_dir, &settings),
        key,
        PrEvent::SeenOpen,
        Pr::InReview,
    )
    .unwrap();
    let look = Look::new(&conn, &reg, &state_dir, &settings, 1_000_000);

    let before = conn.read_locks();
    let seen = look.picture(key).unwrap();

    assert_eq!(seen.threads.len(), 2);
    assert_eq!(conn.read_locks() - before, 1);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn building_twenty_pictures_on_one_look_takes_no_settings_stats() {
    let path = std::env::temp_dir().join(format!("prw-look-stats-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let state_dir = StateDir::new(path.clone());
    std::fs::write(state_dir.config(), json!({"me": "me"}).to_string()).unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    let settings = Settings::of(&state_dir);
    let key = "orders#6";
    let stored = Picture {
        key: key.into(),
        mine: true,
        head: "aaaa002".parse().ok(),
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(PR, key, 1_000_000, &serde_json::to_string(&stored).unwrap())
        .unwrap();
    PullRequest::first_seen(
        &mut Ctx::new(&mut conn, &reg, &state_dir, &settings),
        key,
        PrEvent::SeenOpen,
        Pr::InReview,
    )
    .unwrap();
    let look = Look::new(&conn, &reg, &state_dir, &settings, 1_000_000);

    let before = prw_core::configkept::ConfigKept::stats();
    for _ in 0..20 {
        let _ = look.picture(key).unwrap();
    }
    assert_eq!(prw_core::configkept::ConfigKept::stats() - before, 0);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_write_to_one_pr_rebuilds_only_that_pr_on_a_shared_shelf() {
    let path = std::env::temp_dir().join(format!("prw-look-write-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let state_dir = StateDir::new(path.clone());
    std::fs::write(
        state_dir.config(),
        json!({"me": "me", "auto_push": false}).to_string(),
    )
    .unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    let settings = Settings::of(&state_dir);

    let key_a = "orders#10";
    let key_b = "orders#11";
    for (key, head) in [(key_a, "aaaa010"), (key_b, "aaaa011")] {
        let stored = Picture {
            key: key.into(),
            mine: true,
            head: head.parse().ok(),
            ..Picture::default()
        };
        keep::Keep::on(&conn)
            .put_picture(PR, key, 1_000_000, &serde_json::to_string(&stored).unwrap())
            .unwrap();
        PullRequest::first_seen(
            &mut Ctx::new(&mut conn, &reg, &state_dir, &settings),
            key,
            PrEvent::SeenOpen,
            Pr::InReview,
        )
        .unwrap();
    }

    let shelf = PictureShelf::new();
    let look =
        Look::new(&conn, &reg, &state_dir, &settings, 1_000_000).with_pictures(shelf.clone());

    let pic_a = look.picture(key_a).unwrap();
    let pic_b = look.picture(key_b).unwrap();
    assert!(!pic_a.staged.unread);
    assert!(pic_a.staged.hold_push);
    assert!(!pic_b.staged.unread);
    assert_eq!(shelf.builds(), 2);

    let _ = look.picture(key_a).unwrap();
    let _ = look.picture(key_b).unwrap();
    assert_eq!(shelf.builds(), 2);

    let staged = keep::Staged {
        folder: "/tmp/staged".into(),
        head: "aaaa010".parse().ok(),
        read: None,
    };
    keep::Keep::on(&conn)
        .put_staged(key_a, &staged, 1_000_000)
        .unwrap();
    keep::Keep::on(&conn)
        .note_put(STAGED_UNREAD, key_a, "1")
        .unwrap();
    let pic_a = look.picture(key_a).unwrap();
    assert!(pic_a.staged.fixes);
    assert!(pic_a.staged.unread);
    assert_eq!(shelf.builds(), 3);

    let _ = look.picture(key_b).unwrap();
    assert_eq!(shelf.builds(), 3);

    keep::Keep::on(&conn)
        .put_switch(key_a, "auto_push", true)
        .unwrap();
    let pic_a = look.picture(key_a).unwrap();
    assert!(!pic_a.staged.hold_push);
    assert_eq!(shelf.builds(), 4);

    let _ = look.picture(key_b).unwrap();
    assert_eq!(shelf.builds(), 4);

    let _ = look.fresh_picture(key_b).unwrap();
    assert_eq!(shelf.builds(), 5);

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_write_from_another_connection_invalidates_the_built_look() {
    let path = std::env::temp_dir().join(format!("prw-look-other-conn-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let state_dir = StateDir::new(path.clone());
    std::fs::write(
        state_dir.config(),
        json!({"me": "me", "auto_push": false}).to_string(),
    )
    .unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    let settings = Settings::of(&state_dir);

    let key = "orders#12";
    let stored = Picture {
        key: key.into(),
        mine: true,
        head: "aaaa012".parse().ok(),
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(PR, key, 1_000_000, &serde_json::to_string(&stored).unwrap())
        .unwrap();
    PullRequest::first_seen(
        &mut Ctx::new(&mut conn, &reg, &state_dir, &settings),
        key,
        PrEvent::SeenOpen,
        Pr::InReview,
    )
    .unwrap();

    let shelf = PictureShelf::new();
    let look =
        Look::new(&conn, &reg, &state_dir, &settings, 1_000_000).with_pictures(shelf.clone());

    assert!(look.picture(key).unwrap().staged.hold_push);
    assert_eq!(shelf.builds(), 1);

    let other = prw_store::store::open(&state_dir.db()).unwrap();
    keep::Keep::on(&other)
        .put_switch(key, "auto_push", true)
        .unwrap();
    drop(other);

    assert!(!look.picture(key).unwrap().staged.hold_push);
    assert_eq!(shelf.builds(), 2);

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

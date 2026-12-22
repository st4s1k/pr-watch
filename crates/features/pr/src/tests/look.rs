use super::*;
use crate::cutread::CutRead;
use crate::engine::Ctx;
use crate::event::PrEvent;
use crate::picture::Thread;
use crate::request::PullRequest;
use prw_types::fresh_dir;
use serde_json::json;

#[test]
fn building_one_picture_takes_the_read_lock_once() {
    let path = fresh_dir("prw-look-lock");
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
    let path = fresh_dir("prw-look-stats");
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
    let path = fresh_dir("prw-look-write");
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
fn two_shared_reads_of_one_pr_hand_out_the_same_picture() {
    let path = fresh_dir("prw-look-shared");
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

    let key = "orders#13";
    let stored = Picture {
        key: key.into(),
        mine: true,
        head: "aaaa013".parse().ok(),
        threads: vec![Thread {
            id: "t1".into(),
            by: "ann".into(),
            ..Thread::default()
        }],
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

    let first = look.shared_picture(key).unwrap();
    let second = look.shared_picture(key).unwrap();

    assert!(Rc::ptr_eq(&first, &second));
    assert_eq!(shelf.builds(), 1);

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_write_hands_out_another_shared_picture_and_leaves_the_one_taken_before() {
    let path = fresh_dir("prw-look-shared-write");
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

    let key = "orders#14";
    let stored = Picture {
        key: key.into(),
        mine: true,
        head: "aaaa014".parse().ok(),
        threads: vec![Thread {
            id: "t1".into(),
            by: "ann".into(),
            ..Thread::default()
        }],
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

    let before = look.shared_picture(key).unwrap();
    let staged = keep::Staged {
        folder: "/tmp/staged".into(),
        head: "aaaa014".parse().ok(),
        read: None,
    };
    keep::Keep::on(&conn)
        .put_staged(key, &staged, 1_000_000)
        .unwrap();
    let after = look.shared_picture(key).unwrap();

    assert!(!Rc::ptr_eq(&before, &after));
    assert!(after.staged.fixes);
    assert!(!before.staged.fixes);

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_copied_picture_equals_the_shared_one_and_builds_nothing() {
    let path = fresh_dir("prw-look-shared-copy");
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

    let key = "orders#15";
    let stored = Picture {
        key: key.into(),
        mine: true,
        head: "aaaa015".parse().ok(),
        threads: vec![Thread {
            id: "t1".into(),
            by: "ann".into(),
            ..Thread::default()
        }],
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

    let shared = look.shared_picture(key).unwrap();
    let copied = look.picture(key).unwrap();

    assert_eq!(copied.threads.len(), 1);
    assert_eq!(copied, *shared);
    assert_eq!(shelf.builds(), 1);

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_write_from_another_connection_invalidates_the_built_look() {
    let path = fresh_dir("prw-look-other-conn");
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

#[test]
fn a_cut_read_holds_a_merging_pr_and_its_your_call_and_no_other_state() {
    let path = fresh_dir("prw-look-cut");
    let state_dir = StateDir::new(path.clone());
    std::fs::write(state_dir.config(), json!({"me": "me"}).to_string()).unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    let key = "orders#5";
    let cut = CutRead {
        pr: key.parse().unwrap(),
        why: "HTTP 502".into(),
    };
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, 1_000_000);
    PullRequest::first_seen(&mut ctx, key, PrEvent::SeenOpen, Pr::WaitsForApproval).unwrap();
    cut.keep(ctx.conn).unwrap();
    let never = format!("{}HTTP 502", call::NEVER_WHOLE);
    let mut seen = vec![ctx.picture(key).unwrap()];
    for to in [Pr::Merging, Pr::YourCall] {
        let pr = PullRequest::load(&ctx, key).unwrap();
        pr.enter(&mut ctx, to, prw_core::table::Who::App, &never)
            .unwrap();
        seen.push(ctx.picture(key).unwrap());
    }
    let whole = Picture {
        key: key.into(),
        ..Picture::default()
    };
    CutRead::forget_read_whole(ctx.conn, &[whole]).unwrap();
    seen.push(ctx.picture(key).unwrap());

    let holds: Vec<CutHold> = seen.into_iter().map(|one| one.cut_hold).collect();
    let waits = CutHold::Merge("HTTP 502".into());
    assert_eq!(
        holds,
        [CutHold::Nothing, waits, CutHold::Nothing, CutHold::CallOver]
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

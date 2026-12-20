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

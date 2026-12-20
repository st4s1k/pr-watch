use prw_store::door::Call;
use prw_store::registry::Registry;
use prw_store::store;

use super::*;

const PR_KEY: &str = "acme-orders#171";
const BEGAN: i64 = 1_000_000;

fn send(conn: &mut store::Db, reg: &Registry, event: &str, by: &str, now: i64) {
    let call = Call {
        tbl: "pass",
        key: PR_KEY,
        event,
        by,
        version: None,
        why: Some(event),
        job_kind: None,
    };
    call.send(conn, reg, now).unwrap();
}

fn background(conn: &mut store::Db, reg: &Registry, dir: &std::path::Path) -> Value {
    let state_dir = StateDir::new(dir);
    let mut ctx = Ctx {
        conn,
        state_dir: &state_dir,
        reg,
        now: BEGAN,
        settings: prw_core::config::Settings::of(&state_dir),
        auto_work: prw_store::check::AutoWork {
            fix: true,
            push: true,
        },
        auto_branch: prw_store::check::AutoBranch {
            merge: false,
            rebase: false,
        },
        pictures: prw_pr::pictureshelf::PictureShelf::new(),
    };
    let w = crate::sessionworld::World::new("view");
    View::write(
        &mut ctx,
        &state_dir,
        &Close::of(&state_dir, &w.sessions, &w.programs),
    )
    .unwrap();
    let card = keep::Keep::on(ctx.conn)
        .note_get(CARD, PR_KEY)
        .unwrap()
        .unwrap();
    serde_json::from_str::<Value>(&card).unwrap()["background"].clone()
}

#[test]
fn an_ending_pass_says_it_ends_in_its_background() {
    let dir = std::env::temp_dir().join(format!("prw-rv-view-{}", std::process::id()));
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    crate::register(&mut reg);
    send(&mut conn, &reg, "queue", "app", BEGAN);
    send(&mut conn, &reg, "start", "app", BEGAN);
    let running = background(&mut conn, &reg, &dir);
    assert_eq!(running["phase"], "reviewing", "{running}");
    assert!(running["ending"].is_null(), "{running}");
    send(&mut conn, &reg, "end", "session:review", BEGAN);
    let ending = background(&mut conn, &reg, &dir);
    assert_eq!(ending["ending"], true, "{ending}");
    drop(std::fs::remove_dir_all(&dir));
}

#[test]
fn a_running_pass_says_when_it_was_queued_and_began() {
    let dir = std::env::temp_dir().join(format!("prw-rv-view-when-{}", std::process::id()));
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    crate::register(&mut reg);
    send(&mut conn, &reg, "queue", "app", BEGAN);
    send(&mut conn, &reg, "start", "app", BEGAN + 30);
    let (queued_at, begun_at) = (clock::stamp(BEGAN), clock::stamp(BEGAN + 30));
    let running = background(&mut conn, &reg, &dir);
    assert_eq!(running["queuedAt"], queued_at, "{running}");
    assert_eq!(running["begunAt"], begun_at, "{running}");
    send(&mut conn, &reg, "pause", "you", BEGAN + 60);
    send(&mut conn, &reg, "resume", "you", BEGAN + 90);
    let resumed = background(&mut conn, &reg, &dir);
    assert_eq!(resumed["queuedAt"], queued_at, "{resumed}");
    assert_eq!(
        resumed["begunAt"], begun_at,
        "a resume is no start: {resumed}"
    );
    drop(std::fs::remove_dir_all(&dir));
}

#[test]
fn a_running_pass_says_how_to_open_its_session() {
    let dir = std::env::temp_dir().join(format!("prw-rv-view-attach-{}", std::process::id()));
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    crate::register(&mut reg);
    send(&mut conn, &reg, "queue", "app", BEGAN);
    send(&mut conn, &reg, "start", "app", BEGAN);
    assert!(background(&mut conn, &reg, &dir)["attach"].is_null());
    keep::Keep::on(&conn)
        .note_put(prw_pr::engine::PASS_SESSION, PR_KEY, "orders-171-review")
        .unwrap();
    let running = background(&mut conn, &reg, &dir);
    assert_eq!(
        running["attach"], "ticket-workflow attach orders-171-review",
        "{running}"
    );
    drop(std::fs::remove_dir_all(&dir));
}

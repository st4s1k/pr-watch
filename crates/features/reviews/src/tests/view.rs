use prw_core::door::Call;
use prw_core::store;
use prw_core::table::Registry;

use super::*;

const PR_KEY: &str = "acme-orders#171";
const BEGAN: i64 = 1_000_000;

fn send(conn: &mut store::Connection, reg: &Registry, event: &str, by: &str) {
    let call = Call {
        tbl: "pass",
        key: PR_KEY,
        event,
        by,
        version: None,
        why: Some(event),
        job_kind: None,
    };
    call.send(conn, reg, BEGAN).unwrap();
}

fn background(conn: &mut store::Connection, reg: &Registry, dir: &std::path::Path) -> Value {
    let state_dir = StateDir::new(dir);
    let mut ctx = Ctx {
        conn,
        state_dir: &state_dir,
        reg,
        now: BEGAN,
        auto_fix: true,
        auto_push: true,
        auto_merge: false,
    };
    View::write(&mut ctx, &state_dir).unwrap();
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
    send(&mut conn, &reg, "queue", "app");
    send(&mut conn, &reg, "start", "app");
    let running = background(&mut conn, &reg, &dir);
    assert_eq!(running["phase"], "reviewing", "{running}");
    assert!(running["ending"].is_null(), "{running}");
    send(&mut conn, &reg, "end", "session:review");
    let ending = background(&mut conn, &reg, &dir);
    assert_eq!(ending["ending"], true, "{ending}");
    drop(std::fs::remove_dir_all(&dir));
}

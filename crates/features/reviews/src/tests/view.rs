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

#[test]
fn a_pass_started_before_view_writes_is_not_overwritten_with_empty() {
    struct RacyLane<'a, 'b> {
        ctx: std::cell::RefCell<&'a mut Ctx<'b>>,
        started: std::cell::Cell<bool>,
    }

    impl CtxLane for RacyLane<'_, '_> {
        fn read<T>(&self, job: impl FnOnce(&mut Ctx) -> T) -> Result<T, Failure> {
            Ok(job(&mut self.ctx.borrow_mut()))
        }

        fn write<T: Send + 'static>(
            &self,
            job: impl FnOnce(&mut Ctx) -> T + Send + 'static,
        ) -> Result<T, Failure> {
            let mut guard = self.ctx.borrow_mut();
            let ctx: &mut Ctx = &mut guard;
            if !self.started.replace(true) {
                send(ctx.conn, ctx.reg, "start", "app", BEGAN);
            }
            Ok(job(ctx))
        }
    }

    let dir = std::env::temp_dir().join(format!("prw-rv-view-race-{}", std::process::id()));
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    crate::register(&mut reg);
    send(&mut conn, &reg, "queue", "app", BEGAN);
    let state_dir = StateDir::new(&dir);
    let mut ctx = Ctx {
        conn: &mut conn,
        state_dir: &state_dir,
        reg: &reg,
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
    let w = crate::sessionworld::World::new("view-race");
    let lane = RacyLane {
        ctx: std::cell::RefCell::new(&mut ctx),
        started: std::cell::Cell::new(false),
    };
    View::write_in(
        &lane,
        &state_dir,
        &Close::of(&state_dir, &w.sessions, &w.programs),
    )
    .unwrap();
    let bg = View::background(&conn, &state_dir);
    assert_eq!(bg["running"], json!([PR_KEY]), "{bg}");
    assert_eq!(bg["runs"]["mine"], json!([PR_KEY]), "{bg}");
    drop(std::fs::remove_dir_all(&dir));
}

#[test]
fn view_write_holds_one_write_lock_for_its_read_and_write() {
    struct CountingLane<'a, 'b> {
        ctx: std::cell::RefCell<&'a mut Ctx<'b>>,
        write_locks: std::cell::Cell<u64>,
    }

    impl CtxLane for CountingLane<'_, '_> {
        fn read<T>(&self, job: impl FnOnce(&mut Ctx) -> T) -> Result<T, Failure> {
            Ok(job(&mut self.ctx.borrow_mut()))
        }

        fn write<T: Send + 'static>(
            &self,
            job: impl FnOnce(&mut Ctx) -> T + Send + 'static,
        ) -> Result<T, Failure> {
            let mut guard = self.ctx.borrow_mut();
            let before = guard.conn.read_locks();
            let out = job(&mut guard);
            let after = guard.conn.read_locks();
            self.write_locks.set(after - before);
            Ok(out)
        }
    }

    let dir = std::env::temp_dir().join(format!("prw-rv-view-lock-{}", std::process::id()));
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    crate::register(&mut reg);
    send(&mut conn, &reg, "queue", "app", BEGAN);
    send(&mut conn, &reg, "start", "app", BEGAN);
    send(&mut conn, &reg, "pause", "you", BEGAN + 10);
    let state_dir = StateDir::new(&dir);
    let mut ctx = Ctx {
        conn: &mut conn,
        state_dir: &state_dir,
        reg: &reg,
        now: BEGAN + 10,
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
    let w = crate::sessionworld::World::new("view-lock");
    let lane = CountingLane {
        ctx: std::cell::RefCell::new(&mut ctx),
        write_locks: std::cell::Cell::new(0),
    };
    View::write_in(
        &lane,
        &state_dir,
        &Close::of(&state_dir, &w.sessions, &w.programs),
    )
    .unwrap();
    assert_eq!(lane.write_locks.get(), 1);
    let card = keep::Keep::on(&conn)
        .note_get(CARD, PR_KEY)
        .unwrap()
        .unwrap();
    let parsed: Value = serde_json::from_str(&card).unwrap();
    assert!(parsed["background"]["paused"].is_string(), "{parsed}");
    drop(std::fs::remove_dir_all(&dir));
}

#[test]
fn a_pause_before_view_writes_keeps_paused_on_the_card() {
    struct PauseBeforeWrite<'a, 'b> {
        ctx: std::cell::RefCell<&'a mut Ctx<'b>>,
        paused: std::cell::Cell<bool>,
    }

    impl CtxLane for PauseBeforeWrite<'_, '_> {
        fn read<T>(&self, job: impl FnOnce(&mut Ctx) -> T) -> Result<T, Failure> {
            Ok(job(&mut self.ctx.borrow_mut()))
        }

        fn write<T: Send + 'static>(
            &self,
            job: impl FnOnce(&mut Ctx) -> T + Send + 'static,
        ) -> Result<T, Failure> {
            let mut guard = self.ctx.borrow_mut();
            let ctx: &mut Ctx = &mut guard;
            if !self.paused.replace(true) {
                send(ctx.conn, ctx.reg, "pause", "you", BEGAN + 10);
            }
            Ok(job(ctx))
        }
    }

    let dir = std::env::temp_dir().join(format!("prw-rv-view-pause-race-{}", std::process::id()));
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    crate::register(&mut reg);
    send(&mut conn, &reg, "queue", "app", BEGAN);
    send(&mut conn, &reg, "start", "app", BEGAN);
    let state_dir = StateDir::new(&dir);
    let mut ctx = Ctx {
        conn: &mut conn,
        state_dir: &state_dir,
        reg: &reg,
        now: BEGAN + 10,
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
    let w = crate::sessionworld::World::new("view-pause-race");
    let lane = PauseBeforeWrite {
        ctx: std::cell::RefCell::new(&mut ctx),
        paused: std::cell::Cell::new(false),
    };
    View::write_in(
        &lane,
        &state_dir,
        &Close::of(&state_dir, &w.sessions, &w.programs),
    )
    .unwrap();
    let card = keep::Keep::on(&conn)
        .note_get(CARD, PR_KEY)
        .unwrap()
        .unwrap();
    let parsed: Value = serde_json::from_str(&card).unwrap();
    assert!(parsed["background"]["paused"].is_string(), "{parsed}");
    drop(std::fs::remove_dir_all(&dir));
}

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
    let mut ctx = Ctx::at(conn, reg, &state_dir, BEGAN);
    ctx.auto_work.fix = true;
    ctx.auto_work.push = true;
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
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, BEGAN);
    ctx.auto_work.fix = true;
    ctx.auto_work.push = true;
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
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, BEGAN + 10);
    ctx.auto_work.fix = true;
    ctx.auto_work.push = true;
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
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, BEGAN + 10);
    ctx.auto_work.fix = true;
    ctx.auto_work.push = true;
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

fn in_line(w: &mut crate::sessionworld::World, key: &str, entry: &Entry) {
    w.picture(&prw_pr::picture::Picture {
        key: key.into(),
        ..prw_pr::picture::Picture::default()
    });
    w.ctx(|_, _, _, ctx| {
        prw_pr::request::PullRequest::first_seen(
            ctx,
            key,
            prw_pr::event::PrEvent::SeenOpen,
            prw_pr::pr::Pr::WaitsForApproval,
        )
        .unwrap();
        ReviewPass::of(key).queue(ctx).unwrap();
    });
    entry.put(&mut w.conn, key).unwrap();
}

fn queued_card(w: &mut crate::sessionworld::World, key: &str) -> Value {
    w.ctx(|state_dir, sessions, programs, ctx| {
        View::write(ctx, state_dir, &Close::of(state_dir, sessions, programs))
    })
    .unwrap();
    let card = keep::Keep::on(&w.conn).note_get(CARD, key).unwrap();
    serde_json::from_str::<Value>(&card.unwrap()).unwrap()["queued"].clone()
}

#[test]
fn a_pr_of_the_evening_before_says_it_waited_since_the_hours_started() {
    use crate::sessionworld::{World, KEY, NOW};
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let mut w = World::new("view-waited");
    w.watched();
    let hours_start = NOW - NOW.rem_euclid(60) - 20 * 60;
    let hours = json!({
        "on": true,
        "from": clock::local_time(hours_start),
        "to": clock::local_time(hours_start + 60 * 60),
    });
    Settings::put(&w.state_dir(), &["working_hours"], hours).unwrap();
    let evening_before = Entry {
        at: hours_start - 12 * 60 * 60,
        ..Entry::default()
    };
    in_line(&mut w, KEY, &evening_before);

    let queued = queued_card(&mut w, KEY);
    assert_eq!(
        queued["waitingSince"],
        clock::stamp(hours_start),
        "{queued}"
    );
}

#[test]
fn a_late_pass_says_since_when_it_waits_only_when_the_wait_puts_it_ahead() {
    use crate::sessionworld::{World, KEY, NOW};
    const SMALL: &str = "orders#302";
    let since = NOW - 20 * 60;
    let late = Entry {
        at: since,
        lines: 900,
        ..Entry::default()
    };
    let small = Entry {
        at: NOW,
        lines: 1,
        ..Entry::default()
    };
    let asked = Entry {
        asked: Some(1),
        ..late.clone()
    };
    let placed = Entry {
        placed: Some(1),
        ..late.clone()
    };
    let retry = Entry {
        retry: true,
        ..late.clone()
    };
    let short = Entry {
        short: true,
        ..late.clone()
    };
    let waited = json!(clock::stamp(since));
    for (name, entry, place, waiting_since) in [
        ("full", late, 1, waited),
        ("asked", asked, 1, Value::Null),
        ("placed", placed, 1, Value::Null),
        ("retry", retry, 2, Value::Null),
        ("short", short, 2, Value::Null),
    ] {
        let mut w = World::new(&format!("view-late-{name}"));
        w.watched();
        in_line(&mut w, KEY, &entry);
        in_line(&mut w, SMALL, &small);

        let queued = queued_card(&mut w, KEY);
        assert_eq!(queued["place"], place, "{name}: {queued}");
        assert_eq!(queued["waitingSince"], waiting_since, "{name}: {queued}");
    }
}

#[test]
fn a_waiting_pr_whose_session_cannot_be_read_keeps_no_other_card_from_being_written() {
    const OTHER: &str = "orders#302";
    let mut w = crate::sessionworld::World::new("view-unread");
    w.watched();
    for key in [crate::sessionworld::KEY, OTHER] {
        in_line(
            &mut w,
            key,
            &Entry {
                asked: Some(1),
                ..Entry::default()
            },
        );
    }
    w.conn
        .write(|tx| {
            tx.exec(
                "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state)
                 VALUES ('orders-301-review', 'unread', '', 'orders#301', '', '', '', 1, 'working')",
                [],
            )
        })
        .unwrap();

    let (done, said) = prw_core::log::captured(|| {
        w.ctx(|state_dir, sessions, programs, ctx| {
            View::write(ctx, state_dir, &Close::of(state_dir, sessions, programs))
        })
    });

    done.unwrap();
    let card = |key: &str| {
        let card = keep::Keep::on(&w.conn).note_get(CARD, key).unwrap();
        serde_json::from_str::<Value>(&card.unwrap()).unwrap()
    };
    assert!(card(OTHER)["queued"].is_object(), "{}", card(OTHER));
    let own = card(crate::sessionworld::KEY);
    assert!(own["queued"].is_object(), "{own}");
    assert!(own["queued"]["blockedBy"].is_null(), "{own}");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("orders#301: ") && said[0].contains("unread is no kind of session"),
        "{said:?}"
    );
}

#[test]
fn a_rule_that_starts_reviews_keeps_the_background_active_with_both_switches_off() {
    let state_dir = StateDir::new(prw_types::fresh_dir("prw-rv-view-rule"));
    let conn = store::open(std::path::Path::new(":memory:")).unwrap();
    let off = json!("automatic review is off");
    let rule = |level: &str| json!([{"author": "lena", "review_level": level}]);
    for (rules, active, why) in [
        (rule("full"), true, Value::Null),
        (rule("comments"), true, Value::Null),
        (rule("ask"), false, off.clone()),
        (json!([]), false, off),
    ] {
        let config = json!({"auto_review": {"on": false, "mine": {"on": false}}, "rules": rules});
        std::fs::write(state_dir.config(), config.to_string()).unwrap();
        let shown = View::background(&conn, &state_dir);
        assert_eq!(shown["active"], active, "{config}");
        assert_eq!(shown["why"], why, "{config}");
    }
}

#[test]
fn private_review_alone_starts_nothing_while_automatic_review_is_off() {
    let state_dir = StateDir::new(prw_types::fresh_dir("prw-rv-view-private"));
    let conn = store::open(std::path::Path::new(":memory:")).unwrap();
    let config = json!({"auto_review": {"on": false, "mine": {"on": true}}});
    std::fs::write(state_dir.config(), config.to_string()).unwrap();
    let shown = View::background(&conn, &state_dir);
    assert_eq!(shown["active"], false);
    assert_eq!(shown["why"], "automatic review is off");
}

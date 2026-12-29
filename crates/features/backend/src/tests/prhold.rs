use std::cell::RefCell;

use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_pr::engine::{Ctx, PR};
use prw_pr::event::PrEvent;
use prw_pr::pr::{Pr, STOPPABLE};
use prw_pr::request::PullRequest;
use prw_store::door::Call;
use prw_store::registry::Registry;
use prw_store::store;
use prw_types::statedir::StateDir;

use super::{PrHold, PrStarters};
use crate::error::Hold;

const KEY: &str = "acme-orders#902";

fn stop_mocks(expected: &'static str) -> (impl Sessions, impl Programs) {
    mocks_ending(Some(expected))
}

fn mocks_ending(
    expected: Option<&'static str>,
) -> (
    prw_core::sessions::MockSessions,
    prw_core::programs::MockPrograms,
) {
    let mut sessions = prw_core::sessions::MockSessions::new();
    sessions
        .expect_info()
        .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
    if let Some(expected) = expected {
        sessions
            .expect_end()
            .withf(move |id| id.as_str() == expected)
            .times(1)
            .returning(|_| Ok(()));
    }
    let mut programs = prw_core::programs::MockPrograms::new();
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    (sessions, programs)
}

struct FakeStarters {
    calls: RefCell<Vec<&'static str>>,
    reply: Result<String, Hold>,
}

impl FakeStarters {
    fn ok(msg: &str) -> Self {
        Self {
            calls: RefCell::new(Vec::new()),
            reply: Ok(msg.into()),
        }
    }

    fn err(msg: &str) -> Self {
        Self {
            calls: RefCell::new(Vec::new()),
            reply: Err(Hold::Failed(msg.into())),
        }
    }
}

impl PrStarters for FakeStarters {
    fn fix(&self, _key: &str) -> Result<String, Hold> {
        self.calls.borrow_mut().push("fix");
        self.reply.clone()
    }

    fn conflicts(&self, _key: &str) -> Result<String, Hold> {
        self.calls.borrow_mut().push("conflicts");
        self.reply.clone()
    }

    fn checks(&self, _key: &str) -> Result<String, Hold> {
        self.calls.borrow_mut().push("checks");
        self.reply.clone()
    }

    fn rework(&self, _key: &str) -> Result<String, Hold> {
        self.calls.borrow_mut().push("rework");
        self.reply.clone()
    }

    fn review(&self, _key: &str) -> Result<String, Hold> {
        self.calls.borrow_mut().push("review");
        self.reply.clone()
    }
}

fn setup_stopped(name: &str, left: Pr) -> (std::path::PathBuf, store::Db, Registry) {
    let path = std::env::temp_dir().join(format!("prw-serve-prhold-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let mut conn = store::open(&path.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    for (event, by) in [
        ("seen_draft", "check"),
        ("new_head", "app"),
        (PrEvent::entering(left).as_str(), "app"),
    ] {
        Call {
            tbl: PR,
            key: KEY,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000)
        .unwrap();
    }
    let dir = StateDir::new(&path);
    let mut ctx = Ctx::at(&mut conn, &reg, &dir, 1_500);
    ctx.auto_work.fix = true;
    ctx.auto_work.push = true;
    PullRequest::read(&ctx, KEY)
        .unwrap()
        .unwrap()
        .stop(&mut ctx)
        .unwrap();
    (path, conn, reg)
}

#[test]
fn resume_calls_the_left_states_start_once() {
    let expected = [
        (Pr::Fixing, "fix"),
        (Pr::ConflictsWithMain, "conflicts"),
        (Pr::CheckFailing, "checks"),
        (Pr::Reworking, "rework"),
    ];
    for (left, want) in expected {
        assert!(STOPPABLE.contains(&left));
        let (path, mut conn, reg) = setup_stopped(left.id(), left);
        let dir = StateDir::new(&path);
        let mut ctx = Ctx::at(&mut conn, &reg, &dir, 2_000);
        ctx.auto_work.fix = true;
        ctx.auto_work.push = true;
        let starters = FakeStarters::ok("started");
        let (ok, msg) = PrHold::resume_with(&prw_pr::lane::DirectCtx::on(&mut ctx), KEY, &starters);
        assert!(ok, "{left:?}: {msg}");
        assert_eq!(*starters.calls.borrow(), vec![want]);
        let card = PullRequest::read(&ctx, KEY).unwrap().unwrap();
        assert_eq!(card.kept().state, left.id());
        assert_eq!(card.left(&ctx).unwrap(), None);
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }
}

#[test]
fn a_failed_start_leaves_it_stopped_and_says_why() {
    let (path, mut conn, reg) = setup_stopped("fail", Pr::Fixing);
    let dir = StateDir::new(&path);
    let mut ctx = Ctx::at(&mut conn, &reg, &dir, 2_000);
    ctx.auto_work.fix = true;
    ctx.auto_work.push = true;
    let starters = FakeStarters::err("the branch is gone");
    let (ok, msg) = PrHold::resume_with(&prw_pr::lane::DirectCtx::on(&mut ctx), KEY, &starters);
    assert!(!ok);
    assert_eq!(msg, "the branch is gone");
    assert_eq!(*starters.calls.borrow(), vec!["fix"]);
    let card = PullRequest::read(&ctx, KEY).unwrap().unwrap();
    assert!(card.is_stopped());
    assert_eq!(card.left(&ctx).unwrap(), Some(Pr::Fixing));
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn stop_closes_only_the_session_of_the_state_it_left() {
    use prw_pr::picture::Picture;
    use prw_sessions::end::End;
    use prw_sessions::record::Record;
    use prw_store::keep;
    use prw_types::prkey::PrKey;

    let path =
        std::env::temp_dir().join(format!("prw-serve-prhold-stop-only-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    for (event, by) in [
        ("seen_draft", "check"),
        ("new_head", "app"),
        ("findings", "app"),
    ] {
        Call {
            tbl: PR,
            key: KEY,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000)
        .unwrap();
    }
    keep::Keep::on(&conn)
        .put_picture(
            PR,
            KEY,
            1_000,
            &serde_json::to_string(&Picture::default()).unwrap(),
        )
        .unwrap();
    for (id, kind, job) in [
        ("fix-1", "fix", "fixing"),
        ("rev-1", "review", "review"),
        ("watch-1", "watch", "watch"),
    ] {
        conn.write(|tx| tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began, pass)
             VALUES (?1, ?2, '', ?3, ?4, ?1, '', 1000, 'working', '', 1000, '')",
            [id, kind, KEY, job],
        ))
        .unwrap();
    }

    let (sessions, programs) = stop_mocks("fix-1");
    let end = End::of(&dir, &sessions, &programs);
    let mut ctx = Ctx::at(&mut conn, &reg, &dir, 1_500);
    ctx.auto_work.fix = true;
    ctx.auto_work.push = true;
    let pr: PrKey = KEY.parse().unwrap();
    let (ok, msg) = PrHold::stop_in(&prw_pr::lane::DirectCtx::on(&mut ctx), &pr, &end);
    assert!(ok, "{msg}");
    assert_eq!(
        Record::get(&conn, &"fix-1".parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
    assert_ne!(
        Record::get(&conn, &"rev-1".parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
    assert_ne!(
        Record::get(&conn, &"watch-1".parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn stop_from_reworking_closes_multi_repo_build_session_for_that_repo() {
    use prw_core::session::Kind;
    use prw_pr::picture::Picture;
    use prw_sessions::end::End;
    use prw_sessions::record::Record;
    use prw_store::keep;
    use prw_types::prkey::PrKey;

    let path = std::env::temp_dir().join(format!(
        "prw-serve-prhold-stop-rework-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    for (event, by) in [
        ("seen_draft", "check"),
        ("new_head", "app"),
        ("change_asked", "app"),
    ] {
        Call {
            tbl: PR,
            key: KEY,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000)
        .unwrap();
    }
    let pic = Picture {
        key: KEY.into(),
        ticket: "PRJ-5".parse().ok(),
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(PR, KEY, 1_000, &serde_json::to_string(&pic).unwrap())
        .unwrap();
    for (id, kind, key, pr_key) in [
        ("build-orders", Kind::Build, "PRJ-5@acme-orders", ""),
        ("build-billing", Kind::Build, "PRJ-5@acme-billing", ""),
        ("rev-1", Kind::Review, "", KEY),
    ] {
        let sid: prw_types::SessionId = id.parse().unwrap();
        let rec = Record {
            kind,
            key: prw_sessions::SessionKey::parse(key),
            pr: pr_key.into(),
            host: Some(sid.clone()),
            since: 1_000,
            began: 1_000,
            state: "working".into(),
            ..Record::new(sid)
        };
        Record::claim(&mut conn, &rec, false).unwrap();
    }

    let (sessions, programs) = stop_mocks("build-orders");
    let end = End::of(&dir, &sessions, &programs);
    let mut ctx = Ctx::at(&mut conn, &reg, &dir, 1_500);
    ctx.auto_work.fix = true;
    ctx.auto_work.push = true;
    let pr: PrKey = KEY.parse().unwrap();
    let (ok, msg) = PrHold::stop_in(&prw_pr::lane::DirectCtx::on(&mut ctx), &pr, &end);
    assert!(ok, "{msg}");
    assert_eq!(
        Record::get(&conn, &"build-orders".parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
    assert_ne!(
        Record::get(&conn, &"build-billing".parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
    assert_ne!(
        Record::get(&conn, &"rev-1".parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn stop_from_reworking_moves_its_ticket_to_stopped() {
    use prw_core::session::Kind;
    use prw_pr::picture::Picture;
    use prw_sessions::end::End;
    use prw_sessions::record::Record;
    use prw_store::keep;
    use prw_tickets::ticket::Ticket;
    use prw_types::prkey::PrKey;

    let path = std::env::temp_dir().join(format!(
        "prw-serve-prhold-stop-rework-ticket-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    prw_tickets::register(&mut reg);
    for (event, by) in [
        ("seen_draft", "check"),
        ("new_head", "app"),
        ("change_asked", "app"),
    ] {
        Call {
            tbl: PR,
            key: KEY,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000)
        .unwrap();
    }
    for (event, by) in [
        ("plan", "session:b"),
        ("written", "session:b"),
        ("build_it", "you"),
    ] {
        Call {
            tbl: prw_tickets::STEP_TABLE,
            key: "PRJ-5",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000)
        .unwrap();
    }
    let pic = Picture {
        key: KEY.into(),
        ticket: "PRJ-5".parse().ok(),
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(PR, KEY, 1_000, &serde_json::to_string(&pic).unwrap())
        .unwrap();
    let sid: prw_types::SessionId = "build-5".parse().unwrap();
    let rec = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse("PRJ-5"),
        pr: KEY.into(),
        host: Some(sid.clone()),
        since: 1_000,
        began: 1_000,
        state: "working".into(),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &rec, false).unwrap();

    let (sessions, programs) = stop_mocks("build-5");
    let end = End::of(&dir, &sessions, &programs);
    let mut ctx = Ctx::at(&mut conn, &reg, &dir, 1_500);
    ctx.auto_work.fix = true;
    ctx.auto_work.push = true;
    let pr: PrKey = KEY.parse().unwrap();
    let (ok, msg) = PrHold::stop_in(&prw_pr::lane::DirectCtx::on(&mut ctx), &pr, &end);
    assert!(ok, "{msg}");
    let card = PullRequest::read(&ctx, KEY).unwrap().unwrap();
    assert!(card.is_stopped());
    assert_eq!(card.left(&ctx).unwrap(), Some(Pr::Reworking));
    assert_eq!(Ticket::of(&conn, "PRJ-5").kept_state(), Some("stopped"));
    assert_eq!(
        Record::get(&conn, &"build-5".parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn stop_from_reworking_still_stops_pr_when_ticket_is_in_pr_step() {
    use prw_core::session::Kind;
    use prw_pr::picture::Picture;
    use prw_sessions::end::End;
    use prw_sessions::record::Record;
    use prw_store::keep;
    use prw_tickets::ticket::Ticket;
    use prw_types::prkey::PrKey;

    let path = std::env::temp_dir().join(format!(
        "prw-serve-prhold-stop-rework-prstep-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    prw_tickets::register(&mut reg);
    for (event, by) in [
        ("seen_draft", "check"),
        ("new_head", "app"),
        ("change_asked", "app"),
    ] {
        Call {
            tbl: PR,
            key: KEY,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000)
        .unwrap();
    }
    for (event, by) in [
        ("plan", "session:b"),
        ("written", "session:b"),
        ("build_it", "you"),
        ("test", "session:b"),
        ("pr_opened", "session:b"),
    ] {
        Call {
            tbl: prw_tickets::STEP_TABLE,
            key: "PRJ-6",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000)
        .unwrap();
    }
    let pic = Picture {
        key: KEY.into(),
        ticket: "PRJ-6".parse().ok(),
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(PR, KEY, 1_000, &serde_json::to_string(&pic).unwrap())
        .unwrap();
    let sid: prw_types::SessionId = "build-6".parse().unwrap();
    let rec = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse("PRJ-6"),
        pr: KEY.into(),
        host: Some(sid.clone()),
        since: 1_000,
        began: 1_000,
        state: "working".into(),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &rec, false).unwrap();

    let (sessions, programs) = stop_mocks("build-6");
    let end = End::of(&dir, &sessions, &programs);
    let mut ctx = Ctx::at(&mut conn, &reg, &dir, 1_500);
    ctx.auto_work.fix = true;
    ctx.auto_work.push = true;
    let pr: PrKey = KEY.parse().unwrap();
    let (ok, msg) = PrHold::stop_in(&prw_pr::lane::DirectCtx::on(&mut ctx), &pr, &end);
    assert!(ok, "{msg}");
    let card = PullRequest::read(&ctx, KEY).unwrap().unwrap();
    assert!(card.is_stopped());
    assert_eq!(Ticket::of(&conn, "PRJ-6").kept_state(), Some("pr"));
    assert_eq!(
        Record::get(&conn, &"build-6".parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

struct Working {
    left: Pr,
    dir: StateDir,
    conn: store::Db,
    reg: Registry,
}

impl Working {
    fn on(left: Pr, name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("prw-serve-prhold-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let dir = StateDir::new(&path);
        let mut conn = store::open(&dir.db()).unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        for (event, by) in [
            ("seen_draft", "check"),
            ("new_head", "app"),
            (PrEvent::entering(left).as_str(), "app"),
        ] {
            Call {
                tbl: PR,
                key: KEY,
                event,
                by,
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(&mut conn, &reg, 1_000)
            .unwrap();
        }
        let mut world = Self {
            left,
            dir,
            conn,
            reg,
        };
        let picture = prw_pr::picture::Picture {
            ticket: "PRJ-5".parse().ok(),
            ..prw_pr::picture::Picture::default()
        };
        world.keep_picture(&serde_json::to_string(&picture).unwrap());
        for (id, kind, job) in [
            ("fix-1", "fix", "fixing"),
            ("rev-1", "review", "review"),
            ("watch-1", "watch", "watch"),
        ] {
            world.sql(&format!(
                "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began, pass)
                 VALUES ('{id}', '{kind}', '', '{KEY}', '{job}', '{id}', '', 1000, 'working', '', 1000, '')"
            ));
        }
        world
    }

    fn keep_picture(&self, facts: &str) {
        prw_store::keep::Keep::on(&self.conn)
            .put_picture(PR, KEY, 1_000, facts)
            .unwrap();
    }

    fn sql(&mut self, change: &str) {
        self.conn.write(|tx| tx.exec(change, [])).unwrap();
    }

    fn stop(&mut self, sessions: &dyn Sessions, programs: &dyn Programs) -> (bool, String) {
        let end = prw_sessions::end::End::of(&self.dir, sessions, programs);
        let mut ctx = Ctx::at(&mut self.conn, &self.reg, &self.dir, 1_500);
        ctx.auto_work.fix = true;
        ctx.auto_work.push = true;
        PrHold::stop_in(
            &prw_pr::lane::DirectCtx::on(&mut ctx),
            &KEY.parse().unwrap(),
            &end,
        )
    }

    fn state(&mut self) -> Pr {
        let ctx = Ctx::at(&mut self.conn, &self.reg, &self.dir, 1_500);
        PullRequest::read(&ctx, KEY).unwrap().unwrap().state()
    }

    fn state_of(&self, session: &str) -> String {
        self.conn
            .rx()
            .query_row(
                "SELECT state FROM sessions WHERE id = ?1",
                [session],
                |row| row.get(0),
            )
            .unwrap()
    }

    fn assert_refused_and_untouched(&mut self, why: &str) {
        let (sessions, programs) = mocks_ending(None);
        let (ok, msg) = self.stop(&sessions, &programs);
        assert!(!ok, "{msg}");
        assert!(msg.contains(why), "{msg}");
        assert_eq!(self.state(), self.left);
        assert_eq!(self.state_of("fix-1"), "working");
    }
}

impl Drop for Working {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn stop_is_refused_and_changes_nothing_when_its_own_session_cannot_be_read() {
    let mut world = Working::on(Pr::Fixing, "stop-unread-own");
    world.sql("UPDATE sessions SET kind = 'unread' WHERE id = 'fix-1'");
    world.assert_refused_and_untouched("fix-1");
}

#[test]
fn stop_from_reworking_is_refused_when_its_tickets_session_in_this_repo_cannot_be_read() {
    for key in ["PRJ-5", "PRJ-5@acme-orders"] {
        let mut world = Working::on(Pr::Reworking, "stop-unread-rework");
        world.sql(&format!(
            "UPDATE sessions SET kind = 'unread', key = '{key}', pr = '' WHERE id = 'fix-1'"
        ));
        world.assert_refused_and_untouched("fix-1");
    }
}

#[test]
fn stop_goes_on_past_a_damaged_session_of_other_work_and_names_it_in_the_log() {
    for (left, id, damaged, ended) in [
        (
            Pr::Fixing,
            "of-other-pr",
            "key = '', pr = 'acme-billing#7'",
            Some("fix-1"),
        ),
        (
            Pr::Fixing,
            "of-ticket",
            "key = 'PRJ-5', pr = ''",
            Some("fix-1"),
        ),
        (
            Pr::Reworking,
            "of-other-ticket",
            "key = 'PRJ-6', pr = ''",
            None,
        ),
        (
            Pr::Reworking,
            "of-other-repo",
            "key = 'PRJ-5@acme-billing', pr = ''",
            None,
        ),
    ] {
        let mut world = Working::on(left, "stop-unread-other");
        world.sql(&format!(
            "UPDATE sessions SET id = '{id}', kind = 'unread', {damaged} WHERE id = 'watch-1'"
        ));
        let (sessions, programs) = mocks_ending(ended);
        let ((ok, msg), lines) = prw_core::log::captured(|| world.stop(&sessions, &programs));
        assert!(ok, "{damaged}: {msg}");
        assert_eq!(world.state(), Pr::Stopped);
        if let Some(ended) = ended {
            assert_eq!(world.state_of(ended), "ended");
        }
        let named = lines.iter().filter(|line| line.contains(id)).count();
        assert_eq!(named, 1, "{damaged}: {lines:?}");
    }
}

#[test]
fn stop_is_refused_and_changes_nothing_when_the_picture_cannot_be_read() {
    let mut world = Working::on(Pr::Fixing, "stop-unread-picture");
    world.keep_picture("{");
    world.assert_refused_and_untouched("cannot read what it stored");
}

#[test]
fn a_session_that_does_not_close_at_stop_is_named_in_the_log() {
    let mut world = Working::on(Pr::Fixing, "stop-close-fails");
    prw_store::testhelp::TestDb::refuse_updates(&world.dir.db(), "sessions", "the disk is full")
        .unwrap();
    let (sessions, programs) = stop_mocks("fix-1");
    let ((ok, msg), lines) = prw_core::log::captured(|| world.stop(&sessions, &programs));
    assert!(ok, "{msg}");
    assert_eq!(msg, format!("{KEY}: stopped (0 session(s) ended)"));
    let named: Vec<_> = lines
        .iter()
        .filter(|line| line.contains(KEY) && line.contains("fix-1"))
        .collect();
    assert_eq!(named.len(), 1, "{lines:?}");
    assert!(named[0].contains("the disk is full"), "{lines:?}");
}

#[test]
fn resume_on_waiting_for_gate_in_review_starts_review_immediately() {
    let path = prw_types::fresh_dir("prw-prhold-gated-in-review");
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    let now = 1_762_074_000;
    let reopen = now + 3600;
    for (event, by) in [("seen_draft", "check"), ("new_head", "app")] {
        Call {
            tbl: PR,
            key: KEY,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, now)
        .unwrap();
    }
    {
        let mut ctx = Ctx::at(&mut conn, &reg, &dir, now);
        let pr = PullRequest::load(&ctx, KEY).unwrap();
        pr.hold_for_gate(&mut ctx, Pr::InReview, "5 h stop", reopen)
            .unwrap();
    }
    assert_eq!(
        PullRequest::load(&Ctx::at(&mut conn, &reg, &dir, now), KEY)
            .unwrap()
            .state(),
        Pr::WaitingForGate
    );

    let starters = FakeStarters::ok("review started");
    let (ok, msg) = {
        let mut ctx = Ctx::at(&mut conn, &reg, &dir, now);
        PrHold::resume_with(&prw_pr::lane::DirectCtx::on(&mut ctx), KEY, &starters)
    };

    assert!(ok, "{msg}");
    assert_eq!(
        PullRequest::load(&Ctx::at(&mut conn, &reg, &dir, now), KEY)
            .unwrap()
            .state(),
        Pr::InReview
    );
    assert_eq!(starters.calls.borrow().as_slice(), &["review"]);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn stop_then_resume_from_waiting_for_gate_keeps_resume_to_and_starts_its_worker() {
    use prw_sessions::end::End;
    use prw_types::prkey::PrKey;

    let path = prw_types::fresh_dir("prw-prhold-stop-gated");
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    let now = 1_762_074_000;
    for (event, by) in [("seen_draft", "check"), ("new_head", "app")] {
        Call {
            tbl: PR,
            key: KEY,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, now)
        .unwrap();
    }
    {
        let mut ctx = Ctx::at(&mut conn, &reg, &dir, now);
        let pr = PullRequest::load(&ctx, KEY).unwrap();
        pr.hold_for_gate(&mut ctx, Pr::InReview, "5 h stop", now + 3600)
            .unwrap();
    }

    let (sessions, programs) = mocks_ending(None);
    let end = End::of(&dir, &sessions, &programs);
    let pr_key: PrKey = KEY.parse().unwrap();
    let (stopped_ok, stopped_msg) = {
        let mut ctx = Ctx::at(&mut conn, &reg, &dir, now + 10);
        PrHold::stop_in(&prw_pr::lane::DirectCtx::on(&mut ctx), &pr_key, &end)
    };
    assert!(stopped_ok, "{stopped_msg}");
    {
        let ctx = Ctx::at(&mut conn, &reg, &dir, now + 10);
        let stopped = PullRequest::load(&ctx, KEY).unwrap();
        assert_eq!(stopped.state(), Pr::Stopped);
        assert_eq!(stopped.left(&ctx).unwrap(), Some(Pr::InReview));
        assert_eq!(stopped.gate(&ctx).unwrap(), None);
    }

    let starters = FakeStarters::ok("review started");
    let (ok, msg) = {
        let mut ctx = Ctx::at(&mut conn, &reg, &dir, now + 20);
        PrHold::resume_with(&prw_pr::lane::DirectCtx::on(&mut ctx), KEY, &starters)
    };
    assert!(ok, "{msg}");
    assert_eq!(starters.calls.borrow().as_slice(), &["review"]);
    assert_eq!(
        PullRequest::load(&Ctx::at(&mut conn, &reg, &dir, now + 20), KEY)
            .unwrap()
            .state(),
        Pr::InReview
    );
    let _ = std::fs::remove_dir_all(path);
}

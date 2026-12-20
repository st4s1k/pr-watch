use std::cell::RefCell;

use prw_pr::engine::{Ctx, PR};
use prw_pr::event::PrEvent;
use prw_pr::pr::{Pr, STOPPABLE};
use prw_pr::request::PullRequest;
use prw_store::check::{AutoBranch, AutoWork};
use prw_store::door::Call;
use prw_store::registry::Registry;
use prw_store::store;
use prw_types::statedir::StateDir;

use super::{PrHold, PrStarters};
use crate::error::Hold;

const KEY: &str = "acme-orders#902";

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
    let mut ctx = Ctx {
        conn: &mut conn,
        state_dir: &dir,
        reg: &reg,
        now: 1_500,
        settings: prw_core::config::Settings::of(&dir),
        auto_work: AutoWork {
            fix: true,
            push: true,
        },
        auto_branch: AutoBranch {
            merge: false,
            rebase: false,
        },
        pictures: prw_pr::pictureshelf::PictureShelf::new(),
    };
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
        let mut ctx = Ctx {
            conn: &mut conn,
            state_dir: &dir,
            reg: &reg,
            now: 2_000,
            settings: prw_core::config::Settings::of(&dir),
            auto_work: AutoWork {
                fix: true,
                push: true,
            },
            auto_branch: AutoBranch {
                merge: false,
                rebase: false,
            },
            pictures: prw_pr::pictureshelf::PictureShelf::new(),
        };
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
    let mut ctx = Ctx {
        conn: &mut conn,
        state_dir: &dir,
        reg: &reg,
        now: 2_000,
        settings: prw_core::config::Settings::of(&dir),
        auto_work: AutoWork {
            fix: true,
            push: true,
        },
        auto_branch: AutoBranch {
            merge: false,
            rebase: false,
        },
        pictures: prw_pr::pictureshelf::PictureShelf::new(),
    };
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
    use prw_core::programs::MockPrograms;
    use prw_core::session::ClientError;
    use prw_core::sessions::MockSessions;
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

    let mut sessions = MockSessions::new();
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions
        .expect_end()
        .withf(|id| id.as_str() == "fix-1")
        .times(1)
        .returning(|_| Ok(()));
    let mut programs = MockPrograms::new();
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    let end = End::of(&dir, &sessions, &programs);
    let mut ctx = Ctx {
        conn: &mut conn,
        state_dir: &dir,
        reg: &reg,
        now: 1_500,
        settings: prw_core::config::Settings::of(&dir),
        auto_work: AutoWork {
            fix: true,
            push: true,
        },
        auto_branch: AutoBranch {
            merge: false,
            rebase: false,
        },
        pictures: prw_pr::pictureshelf::PictureShelf::new(),
    };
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
    use prw_core::programs::MockPrograms;
    use prw_core::session::{ClientError, Kind};
    use prw_core::sessions::MockSessions;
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

    let mut sessions = MockSessions::new();
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions
        .expect_end()
        .withf(|id| id.as_str() == "build-orders")
        .times(1)
        .returning(|_| Ok(()));
    let mut programs = MockPrograms::new();
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    let end = End::of(&dir, &sessions, &programs);
    let mut ctx = Ctx {
        conn: &mut conn,
        state_dir: &dir,
        reg: &reg,
        now: 1_500,
        settings: prw_core::config::Settings::of(&dir),
        auto_work: AutoWork {
            fix: true,
            push: true,
        },
        auto_branch: AutoBranch {
            merge: false,
            rebase: false,
        },
        pictures: prw_pr::pictureshelf::PictureShelf::new(),
    };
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
    use prw_core::programs::MockPrograms;
    use prw_core::session::{ClientError, Kind};
    use prw_core::sessions::MockSessions;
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

    let mut sessions = MockSessions::new();
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions
        .expect_end()
        .withf(|id| id.as_str() == "build-5")
        .times(1)
        .returning(|_| Ok(()));
    let mut programs = MockPrograms::new();
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    let end = End::of(&dir, &sessions, &programs);
    let mut ctx = Ctx {
        conn: &mut conn,
        state_dir: &dir,
        reg: &reg,
        now: 1_500,
        settings: prw_core::config::Settings::of(&dir),
        auto_work: AutoWork {
            fix: true,
            push: true,
        },
        auto_branch: AutoBranch {
            merge: false,
            rebase: false,
        },
        pictures: prw_pr::pictureshelf::PictureShelf::new(),
    };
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
    use prw_core::programs::MockPrograms;
    use prw_core::session::{ClientError, Kind};
    use prw_core::sessions::MockSessions;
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

    let mut sessions = MockSessions::new();
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions
        .expect_end()
        .withf(|id| id.as_str() == "build-6")
        .times(1)
        .returning(|_| Ok(()));
    let mut programs = MockPrograms::new();
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    let end = End::of(&dir, &sessions, &programs);
    let mut ctx = Ctx {
        conn: &mut conn,
        state_dir: &dir,
        reg: &reg,
        now: 1_500,
        settings: prw_core::config::Settings::of(&dir),
        auto_work: AutoWork {
            fix: true,
            push: true,
        },
        auto_branch: AutoBranch {
            merge: false,
            rebase: false,
        },
        pictures: prw_pr::pictureshelf::PictureShelf::new(),
    };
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

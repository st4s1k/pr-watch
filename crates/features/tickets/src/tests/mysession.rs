use std::path::PathBuf;
use std::sync::Arc;

use prw_answers::instructions::InstructionAdd;
use prw_core::session::StartError;
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_sessions::lane::Direct;
use prw_store::door::Call;
use prw_store::store;
use prw_store::testhelp::TestDb;
use prw_types::claim::Claim;
use prw_types::statedir::StateDir;
use serde_json::json;

use super::*;
use crate::runparts::RunParts;
use crate::step::Step;

fn world(name: &str) -> (PathBuf, StateDir, Db, Registry) {
    let path = std::env::temp_dir().join(format!("prw-mysess-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let repo_dir = path.join("Workspace/orders");
    std::fs::create_dir_all(&repo_dir).unwrap();
    let claude = path.join(".claude");
    std::fs::create_dir_all(claude.join("skills/my-skill")).unwrap();
    std::fs::write(
        claude.join("skills/my-skill/SKILL.md"),
        "---\nname: my-skill\n---\n",
    )
    .unwrap();
    std::env::set_var("HOME", &path);
    std::env::set_var("CLAUDE_CONFIG_DIR", &claude);
    let dir = StateDir::new(&path);
    std::fs::create_dir_all(dir.join("instructions")).unwrap();
    std::fs::write(
        dir.join("instructions/mine.json"),
        json!({"skill": "my-skill"}).to_string(),
    )
    .unwrap();
    std::fs::write(
        dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders", "path": repo_dir}]}).to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    prw_pr::register(&mut reg);
    reg.add(table_of::<Step>());
    Read::keep(
        &mut conn,
        Arc::new(
            json!({"rows": [{"key": "PRJ-1", "title": "Orders task", "mine": true, "category": "new", "components": []}]}),
        ),
    );
    (path, dir, conn, reg)
}

fn start_with(
    dir: &StateDir,
    conn: &mut Db,
    reg: &Registry,
    setup: impl FnOnce(&mut MockSessions),
) -> Result<String, Error> {
    start_on(dir, &Direct::on(conn), reg, setup)
}

fn start_on(
    dir: &StateDir,
    lane: &impl Lane,
    reg: &Registry,
    setup: impl FnOnce(&mut MockSessions),
) -> Result<String, Error> {
    let mut parts = RunParts::new();
    setup(&mut parts.sessions);
    MySession {
        run: &parts.run(dir, None),
    }
    .start_in(lane, &Arc::new(reg.clone()), "PRJ-1", 1_000_000)
}

fn opens(sessions: &mut MockSessions, while_opening: impl Fn() + Send + 'static) {
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_start()
        .times(1)
        .returning(move |_, _, _, _| {
            while_opening();
            Ok(())
        });
}

fn does_not_open(sessions: &mut MockSessions) {
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Err(StartError::EndedAtOnce("host busy".into())));
}

fn move_ticket(conn: &mut Db, reg: &Registry, events: &[&str]) {
    for event in events {
        Call {
            tbl: crate::flow::TABLE,
            key: "PRJ-1",
            event,
            by: "session:S-plan",
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(conn, reg, 1_000_000)
        .unwrap();
    }
}

fn keep_fixing_pr(conn: &Db) {
    let pic = Picture {
        mine: true,
        ticket: "PRJ-1".parse().ok(),
        ..Picture::default()
    };
    prw_store::keep::Keep::on(conn)
        .put_picture(
            PR,
            "orders#167",
            1_000_000,
            &serde_json::to_string(&pic).unwrap(),
        )
        .unwrap();
    conn.write(|tx| tx.exec(
        "INSERT INTO states (tbl, key, state, version, since, by, why, owner_job) VALUES (?1, 'orders#167', 'fixing', 1, 1000000, 'app', 'finding', 'fix-1')",
        prw_store::store::params![PR],
    )).unwrap();
}

fn pr_at(conn: &Db) -> (String, i64) {
    let kept = prw_store::door::Kept::read(conn, PR, "orders#167")
        .unwrap()
        .unwrap();
    (kept.state, kept.version)
}

fn holder(conn: &Db) -> Option<Holder> {
    prw_store::claimed::Claims(conn)
        .kept(&"PRJ-1".parse().unwrap())
        .map(|claim| claim.holder)
}

struct PrWatchStartsMeanwhile<'a>(Direct<'a>);

impl Lane for PrWatchStartsMeanwhile<'_> {
    fn read<T>(&self, job: impl FnOnce(&Db) -> T) -> Result<T, prw_sessions::Error> {
        self.0.read(job)
    }

    fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, prw_sessions::Error> {
        self.0.write(|conn| {
            let building = Record {
                kind: Kind::Build,
                key: prw_sessions::SessionKey::parse("PRJ-1"),
                state: "working".into(),
                ..Record::new("PRJ-1-build".parse().unwrap())
            };
            Record::claim(conn, &building, false).unwrap();
            job(conn)
        })
    }
}

struct NothingWritten<'a>(Direct<'a>);

impl Lane for NothingWritten<'_> {
    fn read<T>(&self, job: impl FnOnce(&Db) -> T) -> Result<T, prw_sessions::Error> {
        self.0.read(job)
    }

    fn write<T: Send + 'static>(
        &self,
        _: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, prw_sessions::Error> {
        panic!("the start went on to its claim")
    }
}

#[test]
fn a_session_that_does_not_open_leaves_the_ticket_at_its_step_with_no_claim_and_no_plan() {
    for (name, events, step) in [
        ("back-ready", &["plan", "written"][..], "plan_ready"),
        ("back-waits", &["wait"][..], "waits"),
    ] {
        let (path, dir, mut conn, reg) = world(name);
        move_ticket(&mut conn, &reg, events);
        let version = Ticket::of(&conn, "PRJ-1").version();

        let said = start_with(&dir, &mut conn, &reg, does_not_open);

        let said = said.unwrap_err().to_string();
        assert!(said.starts_with("Your session did not open: "), "{said}");
        let ticket = Ticket::of(&conn, "PRJ-1");
        assert_eq!(ticket.kept_state(), Some(step));
        assert_eq!(ticket.version(), version, "{step}");
        assert_eq!(holder(&conn), None);
        assert_eq!(Record::live(&conn).unwrap().len(), 0);
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }
}

#[test]
fn the_ticket_is_held_while_the_session_opens_and_moves_to_not_yours_once_it_is_open() {
    let (path, dir, mut conn, reg) = world("held-first");
    move_ticket(&mut conn, &reg, &["plan", "written"]);
    let seen = Arc::new(std::sync::Mutex::new(None));
    let (kept, db) = (Arc::clone(&seen), dir.db());

    start_with(&dir, &mut conn, &reg, |sessions| {
        opens(sessions, move || {
            let conn = store::open(&db).unwrap();
            let step = Ticket::of(&conn, "PRJ-1").kept_state().map(String::from);
            *kept.lock().unwrap() = Some((holder(&conn), step));
        });
    })
    .unwrap();

    let yours = Some(Holder::Session("Start in my session".into()));
    assert_eq!(
        seen.lock().unwrap().take(),
        Some((yours.clone(), Some("plan_ready".into())))
    );
    assert_eq!(holder(&conn), yours);
    assert_eq!(Ticket::of(&conn, "PRJ-1").kept_state(), Some("not_yours"));
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_pr_leaves_its_fix_only_when_the_session_opens() {
    let (path, dir, mut conn, reg) = world("fixing-pr");
    keep_fixing_pr(&conn);

    start_with(&dir, &mut conn, &reg, does_not_open).unwrap_err();
    assert_eq!(pr_at(&conn), ("fixing".into(), 1));

    start_with(&dir, &mut conn, &reg, |sessions| opens(sessions, || ())).unwrap();
    assert_eq!(pr_at(&conn).0, "your_call");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_claim_from_before_the_press_stays_as_it_was_when_the_session_does_not_open() {
    let terminals = Claim {
        holder: Holder::Terminal,
        at: "2026-12-22T09:00:00Z".into(),
    }
    .note()
    .to_string();
    for (name, note) in [
        ("claimed-before", terminals.as_str()),
        ("unread-before", "{not json"),
    ] {
        let (path, dir, mut conn, reg) = world(name);
        move_ticket(&mut conn, &reg, &["plan", "written"]);
        prw_store::keep::Keep::on(&conn)
            .note_put(prw_store::claimed::NOTE, "PRJ-1", note)
            .unwrap();

        start_with(&dir, &mut conn, &reg, does_not_open).unwrap_err();

        assert_eq!(
            prw_store::keep::Keep::on(&conn)
                .note_get(prw_store::claimed::NOTE, "PRJ-1")
                .unwrap()
                .as_deref(),
            Some(note)
        );
        assert_eq!(Ticket::of(&conn, "PRJ-1").kept_state(), Some("plan_ready"));
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }
}

#[test]
fn a_session_of_pr_watch_that_starts_before_the_claim_keeps_the_terminal_shut() {
    let (path, dir, mut conn, reg) = world("second-look");

    let said = start_on(
        &dir,
        &PrWatchStartsMeanwhile(Direct::on(&mut conn)),
        &reg,
        |sessions| {
            sessions.expect_start().times(0);
        },
    );

    assert_eq!(
        said.unwrap_err().to_string(),
        "PR Watch's session is on PRJ-1: Stop it on its card first"
    );
    assert_eq!(holder(&conn), None);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_start_that_cannot_read_the_sessions_keeps_the_terminal_shut() {
    let (path, dir, mut conn, reg) = world("no-sessions");

    TestDb::rename_table(&dir.db(), "sessions", "sessions_gone").unwrap();
    let said = start_on(
        &dir,
        &NothingWritten(Direct::on(&mut conn)),
        &reg,
        |sessions| {
            sessions.expect_start().times(0);
        },
    );
    TestDb::rename_table(&dir.db(), "sessions_gone", "sessions").unwrap();

    let why = said.unwrap_err();
    assert!(matches!(why, Error::Sessions(_)), "{why:?}");
    assert!(why.to_string().contains("no such table: sessions"), "{why}");
    assert_eq!(holder(&conn), None);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_ticket_that_cannot_move_once_the_session_is_open_keeps_the_claim_and_says_both() {
    let (path, dir, mut conn, reg) = world("no-move");
    move_ticket(&mut conn, &reg, &["plan", "written"]);
    let db = dir.db();

    let said = start_with(&dir, &mut conn, &reg, |sessions| {
        opens(sessions, move || {
            TestDb::rename_table(&db, "pictures", "pictures_gone").unwrap();
        });
    });

    let said = said.unwrap_err().to_string();
    assert!(
        said.starts_with("PRJ-1: your session PRJ-1-orders-mine is open and your claim stays, but"),
        "{said}"
    );
    assert!(said.contains("no such table"), "{said}");
    assert!(said.contains("Claim on its row"), "{said}");
    assert!(holder(&conn).is_some());
    assert_eq!(Ticket::of(&conn, "PRJ-1").kept_state(), Some("plan_ready"));
    assert_eq!(Record::live(&conn).unwrap().len(), 1);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_claim_given_back_while_the_session_opens_moves_nothing() {
    let (path, dir, mut conn, reg) = world("given-back");
    move_ticket(&mut conn, &reg, &["plan", "written"]);
    let db = dir.db();

    let said = start_with(&dir, &mut conn, &reg, |sessions| {
        opens(sessions, move || {
            prw_store::keep::Keep::on(&store::open(&db).unwrap())
                .note_del(prw_store::claimed::NOTE, "PRJ-1")
                .unwrap();
        });
    });

    assert_eq!(
        said.unwrap_err().to_string(),
        "PRJ-1: your session PRJ-1-orders-mine is open, but its claim went while it opened"
    );
    assert_eq!(holder(&conn), None);
    assert_eq!(Ticket::of(&conn, "PRJ-1").kept_state(), Some("plan_ready"));
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn start_claims_opens_session_and_builds_page_with_picked_skill_last() {
    let (path, dir, mut conn, reg) = world("ok");
    Instructions { state_dir: &dir }
        .add_typed(&InstructionAdd {
            kind: "text".into(),
            value: "Use AssertJ".into(),
            ..InstructionAdd::default()
        })
        .unwrap();
    let flag = Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = Arc::clone(&flag);
    let said = start_with(&dir, &mut conn, &reg, |sessions| {
        sessions.expect_list().returning(Vec::new);
        sessions
            .expect_start()
            .times(1)
            .withf(|id, _, _, command| {
                id.as_str() == "PRJ-1-orders-mine"
                    && command.iter().any(|arg| arg == "let's work on PRJ-1")
            })
            .returning(move |_, _, _, command| {
                seen.lock().unwrap().extend(command.iter().cloned());
                Ok(())
            });
    })
    .unwrap();
    assert_eq!(said, "PRJ-1: your session PRJ-1-orders-mine is open");
    assert!(Claims::held(&conn, "PRJ-1").is_some());
    let command = flag.lock().unwrap().clone();
    let at = command
        .iter()
        .position(|arg| arg == "--append-system-prompt-file")
        .unwrap();
    let page = std::fs::read_to_string(&command[at + 1]).unwrap();
    assert!(page.find("Use AssertJ").unwrap() < page.find("## Skill: my-skill").unwrap());
    assert!(page.contains("## Skill: prw-ticket-workflow"));
    assert!(page.contains("`ticket-workflow jira transition <key>`"));
    for refused in [
        "`ticket-workflow step",
        "`ticket-workflow pr-staged",
        "$WORK",
        "the person's checkout",
    ] {
        assert!(!page.contains(refused), "{refused}: {page}");
    }
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn failed_open_gone_piece_and_missing_skill_unclaim_and_leave_no_taken_note() {
    let (path, dir, mut conn, reg) = world("fail");
    let pic = Picture {
        mine: true,
        ticket: "PRJ-1".parse().ok(),
        ..Picture::default()
    };
    prw_store::keep::Keep::on(&conn)
        .put_picture(
            PR,
            "orders#206",
            1_000_000,
            &serde_json::to_string(&pic).unwrap(),
        )
        .unwrap();
    prw_store::keep::Keep::on(&conn)
        .note_put(prw_pr::autofix::HELD_BY, "orders#206", "ORD-734-orders")
        .unwrap();
    let err = start_with(&dir, &mut conn, &reg, does_not_open)
        .unwrap_err()
        .to_string();
    assert!(err.contains("Your session did not open"), "{err}");
    assert!(Claims::held(&conn, "PRJ-1").is_none());
    assert_eq!(
        prw_store::keep::Keep::on(&conn)
            .note_get(prw_pr::autofix::TAKEN, "PRJ-1")
            .unwrap(),
        None
    );
    assert_eq!(
        prw_store::keep::Keep::on(&conn)
            .note_get(prw_pr::autofix::HELD_BY, "orders#206")
            .unwrap()
            .as_deref(),
        Some("ORD-734-orders")
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn missing_piece_refuses_without_claim() {
    let (path, dir, mut conn, reg) = world("gone");
    Instructions { state_dir: &dir }
        .add_typed(&InstructionAdd {
            kind: "text".into(),
            value: "Use AssertJ".into(),
            ..InstructionAdd::default()
        })
        .unwrap();
    std::fs::remove_file(dir.join("instructions/use-assertj.md")).unwrap();
    let said = start_with(&dir, &mut conn, &reg, |sessions| {
        sessions.expect_list().returning(Vec::new);
        sessions.expect_start().times(0);
    })
    .unwrap_err()
    .to_string();
    assert_eq!(
        said,
        "Could not start: your layer is gone: text use-assertj"
    );
    assert!(Claims::held(&conn, "PRJ-1").is_none());
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn unpicked_skill_refuses_to_open() {
    let (path, dir, mut conn, reg) = world("none");
    std::fs::write(
        dir.join("instructions/mine.json"),
        json!({"skill": ""}).to_string(),
    )
    .unwrap();
    let said = start_with(&dir, &mut conn, &reg, |_| {})
        .unwrap_err()
        .to_string();
    assert!(said.starts_with("Pick your skill first"), "{said}");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn menu_is_empty_when_claude_unused_and_opens_terminal_without_skill() {
    let (path, dir, conn, _reg) = world("no-claude");
    let empty_bin = path.join("empty-bin");
    std::fs::create_dir_all(&empty_bin).unwrap();
    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    std::env::set_var("PATH", &empty_bin);
    std::env::set_var("PRW_PLACES", &empty_bin);
    prw_core::cli::providers::Providers::clear_cache();
    std::fs::write(
        dir.config(),
        json!({"sessions": {"cli": "agy"}}).to_string(),
    )
    .unwrap();
    let row = json!({"key": "PRJ-1", "title": "Orders task", "category": "new"});
    let menu = MySession::menu(&MenuFacts::read(&dir, &conn), &row, false);
    let usable = Instructions { state_dir: &dir }.mine_usable();
    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    prw_core::cli::providers::Providers::clear_cache();
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    assert_eq!(menu, json!([]));
    assert!(usable.is_err());
}

#[test]
fn terminal_menu_still_opens_when_no_skill_is_picked() {
    let (path, dir, mut conn, _reg) = world("term");
    std::fs::remove_file(dir.join("instructions/mine.json")).unwrap();
    let yours = Record {
        kind: Kind::Mine,
        key: prw_sessions::SessionKey::parse("PRJ-1"),
        state: "working".into(),
        ..Record::new("PRJ-1-mine".parse().unwrap())
    };
    Record::claim(&mut conn, &yours, false).unwrap();
    let row = json!({"key": "PRJ-1", "title": "Orders task", "category": "new"});
    let facts = MenuFacts::read(&dir, &conn);
    let menu = MySession::menu(&facts, &row, false);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    assert!(!facts.startable);
    assert_eq!(menu[0]["label"], "Open terminal");
}

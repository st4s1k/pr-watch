use std::path::PathBuf;

use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::session::StartError;
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_sessions::lane::Direct;
use prw_store::store;
use prw_types::statedir::StateDir;
use serde_json::json;

use super::*;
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
        json!({
            "repos": [{"repo": "acme/orders", "name": "orders", "path": repo_dir}]
        })
        .to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    Read::keep(
        &mut conn,
        &json!({"rows": [{"key": "PRJ-1", "title": "Orders task", "mine": true, "category": "new", "components": []}]}),
    );
    (path, dir, conn, reg)
}

#[test]
fn start_claims_the_ticket_and_opens_your_session_once() {
    let (path, dir, mut conn, reg) = world("ok");
    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_start()
        .times(1)
        .withf(|id, _job, _setup, command| {
            id.as_str() == "PRJ-1-orders-mine"
                && command.iter().any(|arg| arg == "let's work on PRJ-1")
        })
        .returning(|_, _, _, _| Ok(()));
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();

    let said = MySession {
        run: &crate::ticketrun::TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
    }
    .start_in(
        &Direct::on(&mut conn),
        &Arc::new(reg.clone()),
        "PRJ-1",
        1_000_000,
    )
    .unwrap();

    assert_eq!(said, "PRJ-1: your session PRJ-1-orders-mine is open");
    assert!(Claims::held(&conn, "PRJ-1").is_some());
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_failed_open_unclaims_the_ticket_it_claimed() {
    let (path, dir, mut conn, reg) = world("fail");
    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Err(StartError::EndedAtOnce("host busy".into())));
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();

    let err = MySession {
        run: &crate::ticketrun::TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
    }
    .start_in(
        &Direct::on(&mut conn),
        &Arc::new(reg.clone()),
        "PRJ-1",
        1_000_000,
    )
    .unwrap_err()
    .to_string();

    assert!(err.contains("Your session did not open"), "{err}");
    assert!(Claims::held(&conn, "PRJ-1").is_none());
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_failed_open_leaves_no_taken_note() {
    let (path, dir, mut conn, reg) = world("fail-no-taken");
    let pic = prw_pr::picture::Picture {
        mine: true,
        ticket: "PRJ-1".parse().ok(),
        ..prw_pr::picture::Picture::default()
    };
    prw_store::keep::Keep::on(&conn)
        .put_picture(
            prw_pr::engine::PR,
            "orders#206",
            1_000_000,
            &serde_json::to_string(&pic).unwrap(),
        )
        .unwrap();
    prw_store::keep::Keep::on(&conn)
        .note_put(prw_pr::autofix::HELD_BY, "orders#206", "ORD-734-orders")
        .unwrap();

    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Err(StartError::EndedAtOnce("host busy".into())));
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();

    MySession {
        run: &crate::ticketrun::TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
    }
    .start_in(
        &Direct::on(&mut conn),
        &Arc::new(reg.clone()),
        "PRJ-1",
        1_000_000,
    )
    .unwrap_err();

    assert!(Claims::held(&conn, "PRJ-1").is_none());
    assert_eq!(
        prw_store::keep::Keep::on(&conn)
            .note_get(prw_pr::autofix::TAKEN, "PRJ-1")
            .unwrap(),
        None
    );
    assert_eq!(
        prw_store::keep::Keep::on(&conn)
            .note_get(prw_pr::autofix::TAKEN, "orders#206")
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
fn menu_is_empty_when_claude_unused() {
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

fn opened(name: &str, rows: &[serde_json::Value]) -> (Vec<String>, String) {
    let (path, dir, mut conn, reg) = world(name);
    for row in rows {
        Instructions { state_dir: &dir }.add(row).unwrap();
    }
    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    let flag = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = std::sync::Arc::clone(&flag);
    sessions
        .expect_start()
        .times(1)
        .returning(move |_, _, _, command| {
            seen.lock().unwrap().extend(command.iter().cloned());
            Ok(())
        });
    let (programs, claude, notifier) = (
        MockPrograms::new(),
        MockProvider::new(),
        MockNotifier::new(),
    );
    MySession {
        run: &crate::ticketrun::TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
    }
    .start_in(
        &Direct::on(&mut conn),
        &Arc::new(reg.clone()),
        "PRJ-1",
        1_000_000,
    )
    .unwrap();
    let command = flag.lock().unwrap().clone();
    let at = command
        .iter()
        .position(|arg| arg == "--append-system-prompt-file")
        .expect("the page");
    let page = std::fs::read_to_string(&command[at + 1]).unwrap();
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    (command, page)
}

#[test]
fn the_picked_skill_is_the_pages_last_append() {
    let (command, page) = opened(
        "page",
        &[json!({"kind": "text", "where": "", "value": "Use AssertJ"})],
    );
    let text = page.find("Use AssertJ").expect("the append");
    let skill = page.find("## Skill: my-skill").expect("the picked skill");
    assert!(text < skill, "{page}");
    assert!(
        page.contains("## PR Watch's start and end of this step"),
        "{page}"
    );
    assert_eq!(
        command.last().map(String::as_str),
        Some("let's work on PRJ-1")
    );
}

#[test]
fn your_own_sessions_page_holds_no_word_its_claim_refuses_and_no_limit_of_pr_watchs_sessions() {
    let (_, page) = opened("own", &[]);
    for refused in [
        "`ticket-workflow step",
        "`ticket-workflow pr-staged",
        "$WORK",
        "the person's checkout",
    ] {
        assert!(!page.contains(refused), "{refused}: {page}");
    }
    assert!(
        page.contains("`ticket-workflow jira transition <key>`"),
        "{page}"
    );
    assert!(page.contains("## Skill: prw-ticket-workflow"), "{page}");
}

#[test]
fn a_gone_piece_opens_no_session_and_makes_no_claim() {
    let (path, dir, mut conn, reg) = world("gone");
    Instructions { state_dir: &dir }
        .add(&json!({"kind": "text", "where": "", "value": "Use AssertJ"}))
        .unwrap();
    std::fs::remove_file(dir.join("instructions/use-assertj.md")).unwrap();
    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions.expect_start().times(0);
    let (programs, claude, notifier) = (
        MockPrograms::new(),
        MockProvider::new(),
        MockNotifier::new(),
    );
    let said = MySession {
        run: &crate::ticketrun::TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
    }
    .start_in(
        &Direct::on(&mut conn),
        &Arc::new(reg.clone()),
        "PRJ-1",
        1_000_000,
    )
    .unwrap_err()
    .to_string();
    let claimed = Claims::held(&conn, "PRJ-1").is_some();
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    assert_eq!(
        said,
        "Could not start: your layer is gone: text use-assertj"
    );
    assert!(!claimed);
}

#[test]
fn nothing_picked_still_refuses() {
    let (path, dir, mut conn, reg) = world("none");
    std::fs::write(
        dir.join("instructions/mine.json"),
        json!({"skill": ""}).to_string(),
    )
    .unwrap();
    let sessions = MockSessions::new();
    let (programs, claude, notifier) = (
        MockPrograms::new(),
        MockProvider::new(),
        MockNotifier::new(),
    );
    let said = MySession {
        run: &crate::ticketrun::TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
    }
    .start_in(
        &Direct::on(&mut conn),
        &Arc::new(reg.clone()),
        "PRJ-1",
        1_000_000,
    )
    .unwrap_err()
    .to_string();
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    assert!(said.starts_with("Pick your skill first"), "{said}");
}

#[test]
fn your_session_opens_its_terminal_though_no_skill_is_picked() {
    let (path, dir, mut conn, _reg) = world("terminal-no-skill");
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
    let other = MySession::menu(&facts, &json!({"key": "PRJ-2", "category": "new"}), false);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);

    assert!(!facts.startable);
    assert_eq!(menu[0]["label"], "Open terminal");
    assert_eq!(other, json!([]));
}

use std::path::PathBuf;
use std::sync::Arc;

use prw_answers::instructions::InstructionAdd;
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
        json!({"repos": [{"repo": "acme/orders", "name": "orders", "path": repo_dir}]}).to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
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
    let mut sessions = MockSessions::new();
    setup(&mut sessions);
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    MySession {
        run: &crate::ticketrun::TicketRun {
            state_dir: dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            sorting: &crate::runparts::RunParts::sorting(),
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
    }
    .start_in(
        &Direct::on(conn),
        &Arc::new(reg.clone()),
        "PRJ-1",
        1_000_000,
    )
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
    let err = start_with(&dir, &mut conn, &reg, |sessions| {
        sessions.expect_list().returning(Vec::new);
        sessions
            .expect_start()
            .times(1)
            .returning(|_, _, _, _| Err(StartError::EndedAtOnce("host busy".into())));
    })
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

use std::path::PathBuf;

use mockall::predicate::{eq, function};
use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_sessions::lane::Direct;
use prw_store::door::Call;
use prw_store::keep;
use prw_store::store;
use serde_json::json;

use super::*;
use crate::flow::{Flow, TABLE};

const KEY: &str = "PRJ-2";
const SESSION: &str = "PRJ-2-orders-build";
const T0: i64 = 1_762_074_000;

fn setup(name: &str, finish_in_jira: bool) -> (PathBuf, StateDir, Db, Registry) {
    let path = std::env::temp_dir().join(format!("prw-ticketrun-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let dir = StateDir::new(&path);
    std::fs::write(
        dir.config(),
        json!({
            "me": "me",
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "tickets": {"finish_in_jira": finish_in_jira}
        })
        .to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    for (event, by) in [
        ("plan", "session:b"),
        ("written", "session:b"),
        ("build_it", "you"),
        ("test", "session:b"),
        ("pr_opened", "session:b"),
    ] {
        Call {
            tbl: TABLE,
            key: KEY,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, T0)
        .unwrap();
    }
    let sid: prw_types::SessionId = SESSION.parse().unwrap();
    let record = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse(KEY),
        host: Some(sid.clone()),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &record, false).unwrap();
    let picture = Picture {
        mine: true,
        ticket: KEY.parse().ok(),
        merged: true,
        closed: true,
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(
            PR,
            "orders#167",
            T0,
            &serde_json::to_string(&picture).unwrap(),
        )
        .unwrap();
    conn.write(|tx| tx.exec(
        "INSERT INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, 'merged', 1, ?3, 'check', 'merged')",
        prw_store::store::params![PR, "orders#167", T0],
    ))
    .unwrap();
    Read::keep(
        &mut conn,
        &json!({"rows": [{"key": KEY, "title": "Fix it", "mine": true, "category": "indeterminate", "components": []}]}),
    );
    (path, dir, conn, reg)
}

#[test]
fn the_merge_tells_the_running_session_to_finish_once() {
    let (path, dir, mut conn, reg) = setup("finish-once", true);
    let data = Read::kept(&conn);
    let mut sessions = MockSessions::new();
    let sid: prw_types::SessionId = SESSION.parse().unwrap();
    sessions
        .expect_send()
        .times(1)
        .with(
            eq(sid),
            function(|text: &str| {
                text.contains("PRJ-2's PR #167 merged")
                    && text.contains("After the merge")
                    && text.contains("step PRJ-2 done")
            }),
        )
        .returning(|_, _| Ok(()));
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let flow = Flow {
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
        reg: &reg,
        now: T0 + 120,
    };

    flow.follow(&mut conn, &data);
    assert_eq!(Ticket::of(&conn, KEY).kept_state(), Some("finishing"));
    flow.follow(&mut conn, &data);
    assert_eq!(Ticket::of(&conn, KEY).kept_state(), Some("finishing"));

    let run = TicketRun {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    crate::words::Words {
        session: "x",
        key: KEY,
    }
    .step(&reg, &mut conn, &run, "done", T0 + 180)
    .unwrap();
    assert_eq!(Ticket::of(&conn, KEY).kept_state(), Some("moving_jira"));

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn with_finish_in_jira_off_the_merge_tells_no_session() {
    let (path, dir, mut conn, reg) = setup("finish-off", false);
    let data = Read::kept(&conn);
    let mut sessions = MockSessions::new();
    sessions.expect_send().times(0);
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let flow = Flow {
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
        reg: &reg,
        now: T0 + 120,
    };

    flow.follow(&mut conn, &data);
    assert_eq!(Ticket::of(&conn, KEY).kept_state(), Some("finishing"));
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_message_pr_watch_sends_the_session_carries_the_lines_under_it() {
    let path = std::env::temp_dir().join(format!("prw-story-lines-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let ticket_dir = path.join("tickets/PRJ-3004");
    std::fs::create_dir_all(&ticket_dir).unwrap();
    std::fs::write(ticket_dir.join("prs-status.txt"), "#167 1 finding\n").unwrap();
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let sid: prw_types::SessionId = "PRJ-3004-plan".parse().unwrap();
    let record = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse("PRJ-3004"),
        host: Some(sid.clone()),
        ..Record::new(sid.clone())
    };
    Record::claim(&mut conn, &record, false).unwrap();

    let mut sessions = MockSessions::new();
    let sid: prw_types::SessionId = "PRJ-3004-plan".parse().unwrap();
    sessions
        .expect_send()
        .times(1)
        .with(
            eq(sid),
            function(|text: &str| {
                text.contains("Your task still has open items")
                    && text.contains("Your story's PRs now:\n#167 1 finding")
            }),
        )
        .returning(|_, _| Ok(()));
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let run = TicketRun {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };

    run.tell(
        &conn,
        "PRJ-3004",
        "Your task still has open items: the plan. Continue with them.",
    )
    .unwrap()
    .typed()
    .unwrap();

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn resume_fetches_origin_in_the_tickets_folder_before_its_session_goes_on() {
    use prw_core::git::MockGit;
    use prw_core::session::ClientError;

    let path = std::env::temp_dir().join(format!("prw-ticketrun-fetch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::env::set_var("HOME", &path);
    std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
    let folder = path.join("checkout");
    std::fs::create_dir_all(&folder).unwrap();
    let project_name: String = folder
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let project = path.join("claude/projects").join(project_name);
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("claude-fetch-1.jsonl"), "{}\n").unwrap();
    let dir = StateDir::new(&path);
    let skill = dir.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    for (event, by) in [("read", "you"), ("stop", "you")] {
        Call {
            tbl: TABLE,
            key: "PRJ-88",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, T0)
        .unwrap();
    }
    let sid: prw_types::SessionId = "PRJ-88-orders-plan".parse().unwrap();
    let record = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse("PRJ-88"),
        host: Some(sid.clone()),
        folder: folder.display().to_string(),
        conversation: "claude-fetch-1".parse().ok(),
        state: "ended".into(),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &record, false).unwrap();
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = 'ended' WHERE id = ?1",
            ["PRJ-88-orders-plan"],
        )
    })
    .unwrap();

    let mut git = MockGit::new();
    git.expect_fetch()
        .times(1)
        .with(eq(folder.clone()), eq(Vec::<String>::new()))
        .returning(|_, _| Ok(()));
    let mut sessions = MockSessions::new();
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .returning(|name| (name == "claude").then(|| PathBuf::from("/fake/claude")));
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    let branches = prw_core::githost::MockGitHost::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();

    let run = TicketRun {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: Some(&git),
        branches: Some(&branches),
        reads: None,
    };
    let said = run
        .resume_in(
            &Arc::new(reg.clone()),
            &Direct::on(&mut conn),
            "PRJ-88",
            &Value::Null,
            T0 + 10,
        )
        .unwrap();
    assert!(
        said.contains("resumed, session PRJ-88-orders-plan goes on"),
        "{said}"
    );

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn resume_on_a_stopped_ticket_with_an_open_pr_refuses_and_starts_no_session() {
    let path = std::env::temp_dir().join(format!("prw-ticketrun-openpr-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    for (event, by) in [("read", "you"), ("stop", "you")] {
        Call {
            tbl: TABLE,
            key: "PRJ-2121",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, T0)
        .unwrap();
    }
    let picture = Picture {
        mine: true,
        ticket: "PRJ-2121".parse().ok(),
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(
            PR,
            "orders#138",
            T0,
            &serde_json::to_string(&picture).unwrap(),
        )
        .unwrap();

    let mut sessions = MockSessions::new();
    sessions.expect_start().times(0);
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let run = TicketRun {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };

    let err = run
        .resume_in(
            &Arc::new(reg.clone()),
            &Direct::on(&mut conn),
            "PRJ-2121",
            &Value::Null,
            T0 + 10,
        )
        .unwrap_err();
    assert!(
        err.to_string().contains("on it by hand: orders #138"),
        "{err}"
    );
    assert_eq!(Ticket::of(&conn, "PRJ-2121").kept_state(), Some("stopped"));

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn resume_on_a_stopped_ticket_with_no_conversation_starts_fresh_on_the_same_record() {
    use prw_core::git::MockGit;
    use prw_core::githost::MockGitHost;
    use prw_core::session::ClientError;

    let path = std::env::temp_dir().join(format!("prw-ticketrun-fresh-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let folder = path.join("checkout");
    std::fs::create_dir_all(&folder).unwrap();
    std::env::set_var("HOME", &path);
    std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
    let dir = StateDir::new(&path);
    let skill = dir.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
    std::fs::write(
        dir.config(),
        json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    Read::keep(
        &mut conn,
        &json!({"rows": [{"key": "PRJ-2121", "title": "Add void flag to orders", "mine": true, "category": "indeterminate", "components": []}]}),
    );
    for (event, by) in [("read", "you"), ("stop", "you")] {
        Call {
            tbl: TABLE,
            key: "PRJ-2121",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, T0)
        .unwrap();
    }
    Work {
        repo: "orders".into(),
        folder: folder.display().to_string(),
        branch: String::new(),
    }
    .keep(&mut conn, "PRJ-2121")
    .unwrap();
    let sid: prw_types::SessionId = "PRJ-2121-orders-plan".parse().unwrap();
    let record = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse("PRJ-2121"),
        host: Some(sid.clone()),
        folder: folder.display().to_string(),
        conversation: "claude-fresh-2121".parse().ok(),
        state: "ended".into(),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &record, false).unwrap();
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = 'ended' WHERE id = ?1",
            ["PRJ-2121-orders-plan"],
        )
    })
    .unwrap();

    let git = MockGit::new();
    let branches = MockGitHost::new();
    let mut sessions = MockSessions::new();
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .times(1)
        .withf(|id, _job, _setup, command| {
            id.as_str() == "PRJ-2121-orders-plan"
                && !command.iter().any(|arg| arg == "--resume")
                && command.iter().any(|arg| arg == "--session-id")
                && command.iter().any(|arg| arg == "claude-fresh-2121")
                && command.iter().any(|arg| arg.contains("PRJ-2121"))
        })
        .returning(|_, _, _, _| Ok(()));
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .returning(|name| (name == "claude").then(|| PathBuf::from("/fake/claude")));
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let run = TicketRun {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: Some(&git),
        branches: Some(&branches),
        reads: None,
    };

    let said = run
        .resume_in(
            &Arc::new(reg.clone()),
            &Direct::on(&mut conn),
            "PRJ-2121",
            &Value::Null,
            T0 + 10,
        )
        .unwrap();
    assert!(said.contains("PRJ-2121-orders-plan"), "{said}");
    assert_eq!(Ticket::of(&conn, "PRJ-2121").kept_state(), Some("read"));

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn resume_on_a_stopped_ticket_with_no_session_starts_fresh_plan() {
    use prw_core::git::MockGit;
    use prw_core::githost::MockGitHost;

    let path = std::env::temp_dir().join(format!("prw-ticketrun-nosess-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let folder = path.join("checkout");
    std::fs::create_dir_all(&folder).unwrap();
    std::env::set_var("HOME", &path);
    std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
    let dir = StateDir::new(&path);
    let skill = dir.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
    std::fs::write(
        dir.config(),
        json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    Read::keep(
        &mut conn,
        &json!({"rows": [{"key": "PRJ-2122", "title": "No prior session in orders", "mine": true, "category": "indeterminate", "components": []}]}),
    );
    for (event, by) in [("read", "you"), ("stop", "you")] {
        Call {
            tbl: TABLE,
            key: "PRJ-2122",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, T0)
        .unwrap();
    }
    Work {
        repo: "orders".into(),
        folder: folder.display().to_string(),
        branch: String::new(),
    }
    .keep(&mut conn, "PRJ-2122")
    .unwrap();

    let git = MockGit::new();
    let mut branches = MockGitHost::new();
    branches
        .expect_branches_named()
        .returning(|_, _| Ok(Vec::new()));
    let mut sessions = MockSessions::new();
    sessions
        .expect_start()
        .times(1)
        .withf(|id, _job, _setup, command| {
            id.as_str() == "PRJ-2122-orders-plan"
                && !command.iter().any(|arg| arg == "--resume")
                && command.iter().any(|arg| arg.contains("PRJ-2122"))
        })
        .returning(|_, _, _, _| Ok(()));
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .returning(|name| (name == "claude").then(|| PathBuf::from("/fake/claude")));
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let run = TicketRun {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: Some(&git),
        branches: Some(&branches),
        reads: None,
    };

    run.resume_in(
        &Arc::new(reg.clone()),
        &Direct::on(&mut conn),
        "PRJ-2122",
        &Value::Null,
        T0 + 10,
    )
    .unwrap();
    assert_eq!(Ticket::of(&conn, "PRJ-2122").kept_state(), Some("read"));

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_ticket_stop_moves_its_reworking_pr_to_stopped() {
    let path = std::env::temp_dir().join(format!("prw-ticketrun-rework-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    prw_pr::register(&mut reg);
    Read::keep(
        &mut conn,
        &json!({"rows": [{"key": "PRJ-2123", "title": "Reworking PR", "mine": true, "category": "indeterminate", "components": []}]}),
    );
    Call {
        tbl: TABLE,
        key: "PRJ-2123",
        event: "read",
        by: "you",
        version: None,
        why: Some("read"),
        job_kind: None,
    }
    .send(&mut conn, &reg, T0)
    .unwrap();
    for (event, by) in [
        ("seen_draft", "check"),
        ("new_head", "app"),
        ("change_asked", "app"),
    ] {
        Call {
            tbl: PR,
            key: "acme-orders#903",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, T0)
        .unwrap();
    }
    let pic = serde_json::json!({
        "key": "acme-orders#903",
        "ticket": "PRJ-2123",
        "mine": true,
        "head": "abc1234",
    });
    prw_store::keep::Keep::on(&conn)
        .put_picture(PR, "acme-orders#903", T0, &pic.to_string())
        .unwrap();

    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let run = TicketRun {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };

    run.stop_in(
        &Arc::new(reg.clone()),
        &Direct::on(&mut conn),
        "PRJ-2123",
        &Value::Null,
        T0 + 10,
    )
    .unwrap();
    let ctx = Ctx {
        conn: &mut conn,
        reg: &reg,
        state_dir: &dir,
        now: T0 + 10,
        auto_work: AutoWork {
            fix: false,
            push: false,
        },
        auto_branch: AutoBranch {
            merge: false,
            rebase: false,
        },
    };
    let card = PullRequest::read(&ctx, "acme-orders#903").unwrap().unwrap();
    assert!(card.is_stopped());
    assert_eq!(card.left(&ctx).unwrap(), Some(PrState::Reworking));

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn resume_rework_moves_stopped_ticket_to_build_and_finds_multi_repo_build_session() {
    use prw_core::git::MockGit;
    use prw_core::session::ClientError;

    let path = std::env::temp_dir().join(format!(
        "prw-ticketrun-resume-rework-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::env::set_var("HOME", &path);
    std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
    let folder = path.join("checkout");
    std::fs::create_dir_all(&folder).unwrap();
    let project_name: String = folder
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let project = path.join("claude/projects").join(project_name);
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("claude-rework.jsonl"), "{}\n").unwrap();
    let dir = StateDir::new(&path);
    let skill = dir.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
    std::fs::write(
        dir.config(),
        json!({
            "me": "me",
            "repos": [{"repo": "acme/orders", "name": "orders"}],
        })
        .to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    prw_pr::register(&mut reg);
    Read::keep(
        &mut conn,
        &json!({"rows": [{"key": "PRJ-2124", "title": "Reworking PR", "mine": true, "category": "indeterminate", "components": []}]}),
    );
    for (event, by) in [
        ("plan", "session:b"),
        ("written", "session:b"),
        ("build_it", "you"),
    ] {
        Call {
            tbl: TABLE,
            key: "PRJ-2124",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, T0)
        .unwrap();
    }
    for (event, by) in [
        ("seen_draft", "check"),
        ("new_head", "app"),
        ("change_asked", "app"),
    ] {
        Call {
            tbl: PR,
            key: "orders#904",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, T0)
        .unwrap();
    }
    let pic = json!({
        "key": "orders#904",
        "ticket": "PRJ-2124",
        "mine": true,
        "head": "abc1234",
    });
    keep::Keep::on(&conn)
        .put_picture(PR, "orders#904", T0, &pic.to_string())
        .unwrap();
    let sid: prw_types::SessionId = "PRJ-2124-orders-build".parse().unwrap();
    let rec = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse("PRJ-2124@orders"),
        host: Some(sid.clone()),
        folder: folder.display().to_string(),
        conversation: "claude-rework".parse().ok(),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &rec, false).unwrap();
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = 'ended' WHERE id = 'PRJ-2124-orders-build'",
            [],
        )
    })
    .unwrap();

    let mut git = MockGit::new();
    git.expect_fetch()
        .with(eq(folder.clone()), eq(Vec::<String>::new()))
        .returning(|_, _| Ok(()));
    let mut sessions = MockSessions::new();
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .withf(|id, _, _, command| {
            id.as_str() == "PRJ-2124-orders-build"
                && command
                    .windows(2)
                    .any(|pair| pair == ["--resume", "claude-rework"])
        })
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .returning(|name| (name == "claude").then(|| PathBuf::from("/fake/claude")));
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    let branches = prw_core::githost::MockGitHost::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let run = TicketRun {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: Some(&git),
        branches: Some(&branches),
        reads: None,
    };

    run.stop_in(
        &Arc::new(reg.clone()),
        &Direct::on(&mut conn),
        "PRJ-2124",
        &Value::Null,
        T0 + 10,
    )
    .unwrap();
    assert_eq!(Ticket::of(&conn, "PRJ-2124").step(), Some(Step::Stopped));

    let mut ctx = Ctx {
        conn: &mut conn,
        reg: &reg,
        state_dir: &dir,
        now: T0 + 20,
        auto_work: AutoWork {
            fix: false,
            push: false,
        },
        auto_branch: AutoBranch {
            merge: false,
            rebase: false,
        },
    };
    run.resume_rework(&mut ctx, "orders#904").unwrap();
    assert_eq!(Ticket::of(&conn, "PRJ-2124").step(), Some(Step::Build));

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn resume_rework_rolls_back_stopped_ticket_when_session_start_fails() {
    use prw_core::git::MockGit;
    use prw_core::session::ClientError;

    let path = std::env::temp_dir().join(format!(
        "prw-ticketrun-resume-rework-fail-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::env::set_var("HOME", &path);
    std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
    let folder = path.join("checkout");
    std::fs::create_dir_all(&folder).unwrap();
    let project_name: String = folder
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let project = path.join("claude/projects").join(project_name);
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("claude-rework.jsonl"), "{}\n").unwrap();
    let dir = StateDir::new(&path);
    let skill = dir.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
    std::fs::write(
        dir.config(),
        json!({
            "me": "me",
            "repos": [{"repo": "acme/orders", "name": "orders"}],
        })
        .to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    prw_pr::register(&mut reg);
    Read::keep(
        &mut conn,
        &json!({"rows": [{"key": "PRJ-2125", "title": "Reworking PR", "mine": true, "category": "indeterminate", "components": []}]}),
    );
    for (event, by) in [
        ("plan", "session:b"),
        ("written", "session:b"),
        ("build_it", "you"),
        ("stop", "you"),
    ] {
        Call {
            tbl: TABLE,
            key: "PRJ-2125",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, T0)
        .unwrap();
    }
    let pic = json!({
        "key": "orders#905",
        "ticket": "PRJ-2125",
        "mine": true,
        "head": "abc1234",
    });
    keep::Keep::on(&conn)
        .put_picture(PR, "orders#905", T0, &pic.to_string())
        .unwrap();
    let sid: prw_types::SessionId = "PRJ-2125-orders-build".parse().unwrap();
    let rec = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse("PRJ-2125@orders"),
        host: Some(sid.clone()),
        folder: folder.display().to_string(),
        conversation: "claude-rework".parse().ok(),
        state: "ended".into(),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &rec, false).unwrap();
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = 'ended' WHERE id = 'PRJ-2125-orders-build'",
            [],
        )
    })
    .unwrap();

    let mut git = MockGit::new();
    git.expect_fetch()
        .with(eq(folder.clone()), eq(Vec::<String>::new()))
        .returning(|_, _| Ok(()));
    let mut sessions = MockSessions::new();
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Err(prw_core::session::StartError::EndedAtOnce("boom".into())));
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .returning(|name| (name == "claude").then(|| PathBuf::from("/fake/claude")));
    let branches = prw_core::githost::MockGitHost::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let run = TicketRun {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: Some(&git),
        branches: Some(&branches),
        reads: None,
    };

    let mut ctx = Ctx {
        conn: &mut conn,
        reg: &reg,
        state_dir: &dir,
        now: T0 + 20,
        auto_work: AutoWork {
            fix: false,
            push: false,
        },
        auto_branch: AutoBranch {
            merge: false,
            rebase: false,
        },
    };
    let err = run.resume_rework(&mut ctx, "orders#905").unwrap_err();
    assert!(err.to_string().contains("boom"), "{err}");
    assert_eq!(Ticket::of(&conn, "PRJ-2125").step(), Some(Step::Stopped));

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

fn session_state(conn: &Db, state: &str) {
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = ?1",
            prw_store::store::params![state],
        )
    })
    .unwrap();
}

#[test]
fn the_finish_word_at_a_prompt_is_owed_and_told_once_at_a_later_check() {
    let (path, dir, mut conn, reg) = setup("finish-prompt", true);
    let data = Read::kept(&conn);
    session_state(&conn, "waits_for_approval");
    let mut sessions = MockSessions::new();
    sessions
        .expect_send()
        .times(1)
        .with(
            eq(SESSION.parse::<prw_types::SessionId>().unwrap()),
            function(|text: &str| text.contains("After the merge")),
        )
        .returning(|_, _| Ok(()));
    let (programs, claude, notifier) = (
        MockPrograms::new(),
        MockProvider::new(),
        MockNotifier::new(),
    );
    let run = TicketRun {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    let flow = Flow {
        run: &run,
        reg: &reg,
        now: T0 + 120,
    };

    flow.follow(&mut conn, &data);
    let owed = keep::Keep::on(&conn).note_get("owes-finish", KEY).unwrap();
    session_state(&conn, "idle");
    let again = flow.follow(&mut conn, &data);
    let third = flow.follow(&mut conn, &data);

    assert_eq!(owed.as_deref(), Some("1"));
    assert!(
        again
            .iter()
            .any(|line| line.contains("session PRJ-2-orders-build told")),
        "{again:?}"
    );
    assert!(third.is_empty(), "{third:?}");
    assert_eq!(
        keep::Keep::on(&conn).note_get("owes-finish", KEY).unwrap(),
        None
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_teammates_comment_at_a_prompt_is_not_marked_seen_and_is_told_once_at_the_check_after() {
    use prw_core::jira::ticket::Comment;
    use prw_core::ticketboard::MockTicketBoard;

    let (path, dir, mut conn, _reg) = setup("comment-prompt", true);
    let data = Read::kept(&conn);
    let ticket = Ticket::of(&conn, KEY);
    assert!(ticket.last_session(&conn).is_some());
    keep::Keep::on(&conn)
        .note_put("ticket-comment-seen", KEY, "1")
        .unwrap();
    let mut board = MockTicketBoard::new();
    board.expect_comments().returning(|_| {
        Ok(vec![Comment::from_rest(&json!({
            "id": "2",
            "author": {"displayName": "Alex"},
            "body": "Please check this."
        }))])
    });
    let mut sessions = MockSessions::new();
    sessions
        .expect_send()
        .times(1)
        .with(
            eq(SESSION.parse::<prw_types::SessionId>().unwrap()),
            function(|text: &str| text.contains("a teammate commented on PRJ-2")),
        )
        .returning(|_, _| Ok(()));
    let (programs, claude, notifier) = (
        MockPrograms::new(),
        MockProvider::new(),
        MockNotifier::new(),
    );
    let run = TicketRun {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    let back = crate::back::Back {
        board: &board,
        data: &data,
    };

    session_state(&conn, "waits_for_approval");
    let held = back.follow(&mut conn, &run);
    let seen_held = keep::Keep::on(&conn)
        .note_get("ticket-comment-seen", KEY)
        .unwrap();
    session_state(&conn, "idle");
    let after = back.follow(&mut conn, &run);
    let third = back.follow(&mut conn, &run);

    assert_eq!(seen_held.as_deref(), Some("1"));
    assert!(held[0].contains("waits for your approval"), "{held:?}");
    assert!(after[0].contains("told to session"), "{after:?}");
    assert!(third.is_empty(), "{third:?}");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn resume_while_session_runs_already_succeeds_and_keeps_ticket_out_of_stopped() {
    use prw_core::git::MockGit;
    use prw_core::session::ClientError;

    let path =
        std::env::temp_dir().join(format!("prw-ticketrun-runs-already-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::env::set_var("HOME", &path);
    std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
    let folder = path.join("checkout");
    std::fs::create_dir_all(&folder).unwrap();
    let project_name: String = folder
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let project = path.join("claude/projects").join(project_name);
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("claude-running-1.jsonl"), "{}\n").unwrap();
    let dir = StateDir::new(&path);
    let skill = dir.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    for (event, by) in [("read", "you"), ("stop", "you")] {
        Call {
            tbl: TABLE,
            key: "PRJ-89",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, T0)
        .unwrap();
    }
    let sid: prw_types::SessionId = "PRJ-89-orders-plan".parse().unwrap();
    let record = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse("PRJ-89"),
        host: Some(sid.clone()),
        folder: folder.display().to_string(),
        conversation: "claude-running-1".parse().ok(),
        state: "working".into(),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &record, false).unwrap();
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = 'working' WHERE id = ?1",
            ["PRJ-89-orders-plan"],
        )
    })
    .unwrap();

    let mut git = MockGit::new();
    git.expect_fetch()
        .times(1)
        .with(eq(folder.clone()), eq(Vec::<String>::new()))
        .returning(|_, _| Ok(()));
    let mut sessions = MockSessions::new();
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions.expect_start().times(0);
    let programs = MockPrograms::new();
    let branches = prw_core::githost::MockGitHost::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();

    let run = TicketRun {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: Some(&git),
        branches: Some(&branches),
        reads: None,
    };
    let said = run
        .resume_in(
            &Arc::new(reg.clone()),
            &Direct::on(&mut conn),
            "PRJ-89",
            &Value::Null,
            T0 + 10,
        )
        .unwrap();
    assert!(
        said.contains("resumed, session PRJ-89-orders-plan goes on"),
        "{said}"
    );
    assert_eq!(Ticket::of(&conn, "PRJ-89").kept_state(), Some("read"));

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

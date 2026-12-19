use prw_types::statedir::StateDir;
use std::path::PathBuf;

use mockall::predicate::{eq, function};
use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::session::{ClientError, Kind};
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_store::door::Call;
use prw_store::registry::Registry;
use prw_store::store;

use super::*;
use crate::flow::TABLE;
use crate::step::Step;

fn setup(name: &str, events: &[&str]) -> (PathBuf, StateDir, Db, Registry) {
    let path = std::env::temp_dir().join(format!("prw-parts-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    for event in events {
        Call {
            tbl: TABLE,
            key: "PRJ-1",
            event,
            by: if *event == "build_it" || *event == "stop" {
                "you"
            } else {
                "session:p"
            },
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000_000)
        .unwrap();
    }
    let sid: prw_types::SessionId = "PRJ-1-billing-build".parse().unwrap();
    let part = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse(&unit("PRJ-1", "billing")),
        host: Some(sid.clone()),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &part, false).unwrap();
    (path, dir, conn, reg)
}

fn with_parts<R>(
    dir: &StateDir,
    git: Option<&dyn prw_core::git::Git>,
    branches: Option<&dyn prw_core::githost::GitHost>,
    setup_sessions: impl FnOnce(&mut MockSessions),
    setup_programs: impl FnOnce(&mut MockPrograms),
    f: impl FnOnce(&Parts<'_>) -> R,
) -> R {
    let mut sessions = MockSessions::new();
    setup_sessions(&mut sessions);
    let mut programs = MockPrograms::new();
    setup_programs(&mut programs);
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let run = crate::ticketrun::TicketRun {
        state_dir: dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git,
        branches,
        reads: None,
    };
    f(&Parts { run: &run })
}

#[test]
fn tell_parts_sends_build_it_once_when_the_ticket_is_building() {
    let (path, dir, mut conn, _reg) = setup("tell", &["plan", "written", "build_it"]);
    let sid: prw_types::SessionId = "PRJ-1-billing-build".parse().unwrap();
    let (first, second) = with_parts(
        &dir,
        None,
        None,
        |sessions| {
            sessions
                .expect_send()
                .times(1)
                .with(eq(sid), function(|text: &str| text.contains("Build it:")))
                .returning(|_, _| Ok(()));
        },
        |_| {},
        |parts| (parts.tell_parts(&mut conn), parts.tell_parts(&mut conn)),
    );

    assert_eq!(first, vec!["PRJ-1: Build it: its part in billing was told"]);
    assert!(second.is_empty(), "told once: {second:?}");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn end_parts_closes_a_part_session_when_its_ticket_stopped() {
    let (path, dir, mut conn, _reg) = setup("end", &["plan", "stop"]);
    let sid: prw_types::SessionId = "PRJ-1-billing-build".parse().unwrap();
    let lines = with_parts(
        &dir,
        None,
        None,
        |sessions| {
            sessions
                .expect_end()
                .times(1)
                .with(eq(sid))
                .returning(|_| Ok(()));
            sessions
                .expect_info()
                .returning(|id| Err(ClientError::NotRunning(id.to_string())));
        },
        |programs| {
            programs.expect_find().returning(|_| None);
            programs
                .expect_docker_prune()
                .returning(|_| Ok(String::new()));
        },
        |parts| parts.end_parts(&mut conn),
    );
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("PRJ-1: its part in billing ended"),
        "{lines:?}"
    );
    assert_eq!(
        Record::get(&conn, &"PRJ-1-billing-build".parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

fn session_ended(conn: &Db, id: &str) {
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = 'ended' WHERE id = ?1",
            store::params![id],
        )
    })
    .unwrap();
}

fn second_repo(
    name: &str,
    events: &[&str],
    stopped_before: bool,
) -> (Vec<String>, Vec<String>, Vec<String>) {
    use prw_core::git::MockGit;
    use prw_core::githost::MockGitHost;

    let (path, dir, mut conn, _reg) = setup(name, events);
    std::env::set_var("HOME", &path);
    let clone = dir.checkouts().join(".repos").join("payments");
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    std::fs::write(
        dir.config(),
        json!({
            "repos": [
                {"repo": "acme/orders", "name": "orders"},
                {"repo": "acme/payments", "name": "payments"}
            ]
        })
        .to_string(),
    )
    .unwrap();
    let work_dir = dir.ticket_work(&"PRJ-1".parse().unwrap());
    std::fs::create_dir_all(&work_dir).unwrap();
    std::fs::write(
        work_dir.join("plan.md"),
        "Repo: orders\nAlso in: payments: update webhook\n",
    )
    .unwrap();
    Work {
        repo: "orders".into(),
        folder: path.join("orders").display().to_string(),
        branch: String::new(),
    }
    .keep(&mut conn, "PRJ-1")
    .unwrap();
    let main_sid: prw_types::SessionId = "PRJ-1-orders-plan".parse().unwrap();
    let main_session = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse("PRJ-1"),
        host: Some(main_sid.clone()),
        ..Record::new(main_sid)
    };
    Record::claim(&mut conn, &main_session, false).unwrap();
    if stopped_before {
        session_ended(&conn, "PRJ-1-billing-build");
        let sid: prw_types::SessionId = "PRJ-1-payments-build".parse().unwrap();
        let ended = Record {
            kind: Kind::Build,
            key: prw_sessions::SessionKey::parse(&unit("PRJ-1", "payments")),
            host: Some(sid.clone()),
            ..Record::new(sid)
        };
        Record::claim(&mut conn, &ended, false).unwrap();
        session_ended(&conn, "PRJ-1-payments-build");
        Parts::keep_it(
            &mut conn,
            &unit("PRJ-1", "payments"),
            &Kept {
                built: true,
                ended: "its ticket stopped".into(),
            },
        );
    }
    for id in ["PRJ-1-billing-build", "PRJ-1-orders-plan"] {
        Record::set_restarted(&mut conn, &id.parse().unwrap(), true).unwrap();
    }
    let skill = dir.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();

    let target = dir.ticket_worktree(&"payments".parse().unwrap(), &"PRJ-1".parse().unwrap());
    let mut git = MockGit::new();
    git.expect_fetch()
        .times(1)
        .with(eq(clone.clone()), eq(Vec::<String>::new()))
        .returning(|_, _| Ok(()));
    git.expect_default_branch().returning(|_| "main".into());
    git.expect_prune_worktrees().return_const(());
    git.expect_add_worktree()
        .times(1)
        .with(eq(clone), eq(target), eq("origin/main"))
        .returning(|_, _, _| Ok(()));
    let branches = MockGitHost::new();
    let data = json!({"rows": [{"key": "PRJ-1"}]});
    let (begun, told, told_again) = with_parts(
        &dir,
        Some(&git),
        Some(&branches),
        |sessions| {
            sessions
                .expect_info()
                .returning(|id| Err(ClientError::NotRunning(id.to_string())));
            sessions
                .expect_start()
                .times(1)
                .withf(|id, _job, _setup, command| {
                    id.as_str().contains("payments")
                        && command.iter().any(|arg| arg.contains("update webhook"))
                })
                .returning(|_, _, _, _| Ok(()));
            sessions.expect_send().returning(|_, _| Ok(()));
        },
        |programs| {
            programs
                .expect_find()
                .returning(|name| (name == "claude").then(|| PathBuf::from("/fake/claude")));
            programs
                .expect_docker_prune()
                .returning(|_| Ok(String::new()));
        },
        |parts| {
            let begun = parts.begin_parts(&mut conn, &data);
            let told = parts.tell_parts(&mut conn);
            let told_again = parts.tell_parts(&mut conn);
            (begun, told, told_again)
        },
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    (begun, told, told_again)
}

#[test]
fn begin_parts_checks_out_second_repo_and_starts_its_part_session() {
    let (begun, _, _) = second_repo("begin", &["plan", "written"], false);
    assert_eq!(begun.len(), 1, "{begun:?}");
    assert!(begun[0].contains("change in payments"), "{begun:?}");
}

#[test]
fn a_part_started_again_after_a_stop_is_told_build_it_again_once() {
    let (begun, told, told_again) = second_repo("again", &["plan", "written", "build_it"], true);
    assert_eq!(begun.len(), 1, "{begun:?}");
    assert_eq!(told, vec!["PRJ-1: Build it: its part in payments was told"]);
    assert_eq!(told_again, [] as [String; 0]);
}

#[test]
fn order_marks_second_pr_to_merge_after_the_first() {
    use prw_pr::engine::PR;
    use prw_pr::picture::Picture;
    use prw_store::keep;

    let (path, dir, mut conn, _reg) = setup(
        "order",
        &["plan", "written", "build_it", "test", "pr_opened"],
    );
    let work_dir = dir.ticket_work(&"PRJ-1".parse().unwrap());
    std::fs::create_dir_all(&work_dir).unwrap();
    std::fs::write(work_dir.join("plan.md"), "Merges first: orders\n").unwrap();
    for (key, ticket) in [("orders#167", "PRJ-1"), ("ops#168", "PRJ-1")] {
        let pic = Picture {
            key: key.into(),
            mine: true,
            ticket: ticket.parse().ok(),
            ..Picture::default()
        };
        keep::Keep::on(&conn)
            .put_picture(PR, key, 1_000_000, &serde_json::to_string(&pic).unwrap())
            .unwrap();
    }
    let found = Pr::by_ticket(&conn);
    let lines = with_parts(
        &dir,
        None,
        None,
        |_| {},
        |_| {},
        |parts| parts.order(&mut conn, "PRJ-1", &found["PRJ-1"]),
    );
    assert_eq!(lines, vec!["ops#168: merges after orders#167"]);
    assert_eq!(
        keep::Keep::on(&conn)
            .note_get("after", "ops#168")
            .unwrap()
            .as_deref(),
        Some("orders#167")
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn build_it_at_a_prompt_is_not_marked_built_and_goes_once_at_the_check_after() {
    let (path, dir, mut conn, _reg) = setup("tell-prompt", &["plan", "written", "build_it"]);
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = 'waits_for_approval' WHERE id = 'PRJ-1-billing-build'",
            [],
        )
    })
    .unwrap();
    let (held, after, third) = with_parts(
        &dir,
        None,
        None,
        |sessions| {
            sessions
                .expect_send()
                .times(1)
                .with(
                    eq("PRJ-1-billing-build"
                        .parse::<prw_types::SessionId>()
                        .unwrap()),
                    function(|text: &str| text.contains("Build it:")),
                )
                .returning(|_, _| Ok(()));
        },
        |_| {},
        |parts| {
            let held = parts.tell_parts(&mut conn);
            conn.write(|tx| tx.exec("UPDATE sessions SET state = 'idle'", []))
                .unwrap();
            let after = parts.tell_parts(&mut conn);
            let third = parts.tell_parts(&mut conn);
            (held, after, third)
        },
    );

    assert!(held.is_empty(), "{held:?}");
    assert_eq!(after, vec!["PRJ-1: Build it: its part in billing was told"]);
    assert!(third.is_empty(), "{third:?}");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn reopened_ticket_starts_and_keeps_part_session_despite_old_merged_or_closed_pr() {
    use prw_core::git::MockGit;
    use prw_core::githost::MockGitHost;
    use prw_pr::engine::PR;
    use prw_pr::picture::Picture;

    for (case, old_merged) in [("merged", true), ("closed", false)] {
        let path =
            std::env::temp_dir().join(format!("prw-parts-reopen-{}-{case}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let dir = StateDir::new(&path);
        let mut conn = store::open(&dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<Step>());
        for (event, by, t) in [
            ("plan", "session:p", 100),
            ("written", "session:p", 110),
            ("build_it", "you", 120),
            ("test", "session:b", 130),
            ("pr_opened", "session:b", 140),
            ("merged", "check", 150),
            ("delivered", "session:b", 155),
            ("in_jira", "check", 160),
            ("reopened", "check", 900),
            ("written", "session:p2", 1000),
        ] {
            Call {
                tbl: TABLE,
                key: "PRJ-4",
                event,
                by,
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(&mut conn, &reg, t)
            .unwrap();
        }
        let old_pic = Picture {
            key: "payments#31".into(),
            mine: true,
            ticket: "PRJ-4".parse().ok(),
            merged: old_merged,
            closed: true,
            ..Picture::default()
        };
        let old_state = if old_merged { "merged" } else { "closed" };
        keep::Keep::on(&conn)
            .put_picture(
                PR,
                "payments#31",
                150,
                &serde_json::to_string(&old_pic).unwrap(),
            )
            .unwrap();
        conn.write(|tx| {
            tx.exec(
                "INSERT INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, ?3, 1, ?4, 'check', ?3)",
                prw_store::store::params![PR, "payments#31", old_state, 150],
            )
        })
        .unwrap();

        std::env::set_var("HOME", &path);
        let clone = dir.checkouts().join(".repos").join("payments");
        std::fs::create_dir_all(clone.join(".git")).unwrap();
        std::fs::write(
            dir.config(),
            json!({
                "repos": [
                    {"repo": "acme/orders", "name": "orders"},
                    {"repo": "acme/payments", "name": "payments"}
                ]
            })
            .to_string(),
        )
        .unwrap();
        let work_dir = dir.ticket_work(&"PRJ-4".parse().unwrap());
        std::fs::create_dir_all(&work_dir).unwrap();
        std::fs::write(
            work_dir.join("plan.md"),
            "Repo: orders\nAlso in: payments: update webhook\n",
        )
        .unwrap();
        Work {
            repo: "orders".into(),
            folder: path.join("orders").display().to_string(),
            branch: "PRJ-4-fix".into(),
        }
        .keep(&mut conn, "PRJ-4")
        .unwrap();
        let main_sid: prw_types::SessionId = "PRJ-4-orders-plan".parse().unwrap();
        let main_session = Record {
            kind: Kind::Plan,
            key: prw_sessions::SessionKey::parse("PRJ-4"),
            host: Some(main_sid.clone()),
            began: 950,
            since: 950,
            ..Record::new(main_sid.clone())
        };
        Record::claim(&mut conn, &main_session, false).unwrap();
        Record::set_restarted(&mut conn, &main_sid, true).unwrap();
        let skill = dir.session_skills().join("skills/prw-pr-implement");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();

        let target = dir.ticket_worktree(&"payments".parse().unwrap(), &"PRJ-4".parse().unwrap());
        let mut git = MockGit::new();
        git.expect_fetch()
            .times(1)
            .with(eq(clone.clone()), eq(Vec::<String>::new()))
            .returning(|_, _| Ok(()));
        git.expect_default_branch().returning(|_| "main".into());
        git.expect_prune_worktrees().return_const(());
        git.expect_add_worktree()
            .times(1)
            .with(eq(clone), eq(target), eq("origin/main"))
            .returning(|_, _, _| Ok(()));
        let branches = MockGitHost::new();
        let data = json!({"rows": [{"key": "PRJ-4"}]});
        with_parts(
            &dir,
            Some(&git),
            Some(&branches),
            |sessions| {
                sessions
                    .expect_info()
                    .returning(|id| Err(ClientError::NotRunning(id.to_string())));
                sessions
                    .expect_start()
                    .times(1)
                    .returning(|_, _, _, _| Ok(()));
                sessions.expect_end().times(1).returning(|_| Ok(()));
            },
            |programs| {
                programs
                    .expect_find()
                    .returning(|name| (name == "claude").then(|| PathBuf::from("/fake/claude")));
                programs
                    .expect_docker_prune()
                    .returning(|_| Ok(String::new()));
            },
            |parts| {
                let started = parts.begin_parts(&mut conn, &data);
                assert_eq!(started.len(), 1, "{case}: {started:?}");
                assert_eq!(
                    Work::of(&conn, "PRJ-4@payments").unwrap().branch,
                    "PRJ-4-fix"
                );
                let ended_none = parts.end_parts(&mut conn);
                assert!(ended_none.is_empty(), "{case}: {ended_none:?}");

                let new_pic = Picture {
                    key: "payments#32".into(),
                    mine: true,
                    ticket: "PRJ-4".parse().ok(),
                    merged: true,
                    closed: true,
                    ..Picture::default()
                };
                keep::Keep::on(&conn)
                    .put_picture(
                        PR,
                        "payments#32",
                        1100,
                        &serde_json::to_string(&new_pic).unwrap(),
                    )
                    .unwrap();
                conn.write(|tx| {
                    tx.exec(
                        "INSERT INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, 'merged', 1, ?3, 'check', 'merged')",
                        prw_store::store::params![PR, "payments#32", 1100],
                    )
                })
                .unwrap();
                let ended_now = parts.end_parts(&mut conn);
                assert_eq!(ended_now.len(), 1, "{case}: {ended_now:?}");
                let started_after = parts.begin_parts(&mut conn, &data);
                assert!(started_after.is_empty(), "{case}: {started_after:?}");
            },
        );

        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }
}

#[test]
fn order_ignores_old_merged_first_repo_pr_after_reopen() {
    use prw_pr::engine::PR;
    use prw_pr::picture::Picture;

    let path = std::env::temp_dir().join(format!("prw-parts-order-reopen-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    for (event, by, t) in [
        ("plan", "session:p", 100),
        ("written", "session:p", 110),
        ("build_it", "you", 120),
        ("test", "session:b", 130),
        ("pr_opened", "session:b", 140),
        ("merged", "check", 150),
        ("delivered", "session:b", 155),
        ("in_jira", "check", 160),
        ("reopened", "check", 900),
    ] {
        Call {
            tbl: TABLE,
            key: "PRJ-4",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, t)
        .unwrap();
    }
    let work_dir = dir.ticket_work(&"PRJ-4".parse().unwrap());
    std::fs::create_dir_all(&work_dir).unwrap();
    std::fs::write(work_dir.join("plan.md"), "Merges first: orders\n").unwrap();
    let old_orders = Picture {
        key: "orders#167".into(),
        mine: true,
        ticket: "PRJ-4".parse().ok(),
        merged: true,
        closed: true,
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(
            PR,
            "orders#167",
            150,
            &serde_json::to_string(&old_orders).unwrap(),
        )
        .unwrap();
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, 'merged', 1, ?3, 'check', 'merged')",
            prw_store::store::params![PR, "orders#167", 150],
        )
    })
    .unwrap();
    let new_payments = Picture {
        key: "payments#32".into(),
        mine: true,
        ticket: "PRJ-4".parse().ok(),
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(
            PR,
            "payments#32",
            1100,
            &serde_json::to_string(&new_payments).unwrap(),
        )
        .unwrap();

    let found = Pr::by_ticket(&conn);
    let lines = with_parts(
        &dir,
        None,
        None,
        |_| {},
        |_| {},
        |parts| parts.order(&mut conn, "PRJ-4", &found["PRJ-4"]),
    );
    assert_eq!(lines, vec!["payments#32: merges after orders"]);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

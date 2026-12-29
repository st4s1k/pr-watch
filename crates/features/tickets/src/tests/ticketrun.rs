use std::path::PathBuf;
use std::sync::Arc;

use mockall::predicate::{eq, function};
use prw_core::git::MockGit;
use prw_core::githost::MockGitHost;
use prw_core::jira::ticket::Comment;
use prw_core::session::ClientError;
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_core::ticketboard::MockTicketBoard;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_sessions::lane::Direct;
use prw_store::door::Call;
use prw_store::keep;
use prw_store::store;
use serde_json::json;

use super::*;
use crate::flow::{Flow, TABLE};
use crate::rules::owedword::{OwedOutcome, OwedWord};
use crate::runparts::{
    damage_session, keep_unread_session, mend_session, programs_with_claude, RunParts,
};
use crate::tellowed::TellOwed;

const KEY: &str = "PRJ-2";
const SESSION: &str = "PRJ-2-orders-build";
const T0: i64 = 1_762_074_000;

fn setup(name: &str, finish_in_jira: bool) -> (PathBuf, StateDir, Db, Registry) {
    let path = std::env::temp_dir().join(format!("prw-ticketrun-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let dir = StateDir::new(&path);
    let skill = dir.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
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
    crate::register(&mut reg);
    prw_pr::register(&mut reg);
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
        Arc::new(
            json!({"rows": [{"key": KEY, "title": "Fix it", "mine": true, "category": "indeterminate", "components": []}]}),
        ),
    );
    (path, dir, conn, reg)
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

fn with_run<R>(
    dir: &StateDir,
    git: Option<&dyn prw_core::git::Git>,
    branches: Option<&dyn prw_core::githost::GitHost>,
    setup_sessions: impl FnOnce(&mut MockSessions),
    run: impl FnOnce(&TicketRun<'_>) -> R,
) -> R {
    let mut parts = RunParts {
        programs: programs_with_claude(),
        ..RunParts::new()
    };
    setup_sessions(&mut parts.sessions);
    let ticket_run = TicketRun {
        git,
        branches,
        ..parts.run(dir, None)
    };
    run(&ticket_run)
}

#[test]
fn finish_and_teammate_prompt_wire_session_send_and_owed_finish() {
    let (path, dir, mut conn, reg) = setup("finish-prompt", true);
    let ticket_dir = path.join("tickets/PRJ-2");
    std::fs::create_dir_all(&ticket_dir).unwrap();
    std::fs::write(ticket_dir.join("prs-status.txt"), "#167 1 finding\n").unwrap();
    let data = Read::kept(&conn);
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

    with_run(
        &dir,
        None,
        None,
        |sessions| {
            sessions
                .expect_send()
                .times(2)
                .with(
                    eq(SESSION.parse::<prw_types::SessionId>().unwrap()),
                    function(|text: &str| {
                        (text.contains("After the merge")
                            || text.contains("a teammate commented on PRJ-2"))
                            && text.contains("Your story's PRs now:\n#167 1 finding")
                    }),
                )
                .returning(|_, _| Ok(()));
        },
        |run| {
            let flow = Flow {
                run,
                reg: &reg,
                now: T0 + 120,
            };
            let back = crate::back::Back {
                board: &board,
                data: &data,
            };

            session_state(&conn, "waits_for_approval");
            flow.follow(&mut conn, &data);
            assert_eq!(
                keep::Keep::on(&conn)
                    .note_get("owes-finish", KEY)
                    .unwrap()
                    .as_deref(),
                Some("1")
            );
            let held = back.follow(&mut conn, run);
            assert!(held[0].contains("waits for your approval"), "{held:?}");

            session_state(&conn, "idle");
            let again = flow.follow(&mut conn, &data);
            assert!(again
                .iter()
                .any(|line| line.contains("session PRJ-2-orders-build told")));
            assert_eq!(
                keep::Keep::on(&conn).note_get("owes-finish", KEY).unwrap(),
                None
            );
            let after = back.follow(&mut conn, run);
            assert!(after[0].contains("told to session"), "{after:?}");
        },
    );

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

fn subtask_with_open_sibling(name: &str) -> (PathBuf, StateDir, Db) {
    let (path, dir, mut conn, _reg) = setup(name, true);
    let subtask = |key: &str, title: &str| json!({"key": key, "title": title, "mine": true, "category": "indeterminate", "components": [], "subtask": true, "parent": {"key": "PRJ-1"}});
    Read::keep(
        &mut conn,
        Arc::new(json!({"rows": [subtask(KEY, "Fix it"), subtask("PRJ-3", "Tests only")]})),
    );
    keep::Keep::on(&conn)
        .note_put("owes-finish", KEY, "1")
        .unwrap();
    (path, dir, conn)
}

#[test]
fn a_subtask_is_not_told_to_finish_while_the_kept_tickets_cannot_be_read() {
    let (path, dir, conn) = subtask_with_open_sibling("finish-unread");
    prw_store::testhelp::TestDb::rename_table(&dir.db(), "serve", "serve_gone").unwrap();

    let line = with_run(
        &dir,
        None,
        None,
        |sessions| {
            sessions.expect_send().times(0);
        },
        |run| {
            TellOwed { run }
                .one(&conn, KEY, OwedWord::Finish)
                .map(OwedOutcome::line)
        },
    );

    let line = line.expect("a line says why the session was not told");
    assert!(line.contains("was not told"), "{line}");
    prw_store::testhelp::TestDb::rename_table(&dir.db(), "serve_gone", "serve").unwrap();
    assert_eq!(
        keep::Keep::on(&conn)
            .note_get("owes-finish", KEY)
            .unwrap()
            .as_deref(),
        Some("1")
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn an_owed_word_waits_while_its_tickets_step_cannot_be_read_and_is_told_after() {
    let (path, dir, conn) = subtask_with_open_sibling("finish-step-unread");
    for word in OwedWord::ALL {
        keep::Keep::on(&conn)
            .note_put(word.note(), KEY, "1")
            .unwrap();
    }
    conn.write(|tx| {
        tx.exec(
            "UPDATE states SET state = 'finishing' WHERE tbl = ?1 AND key = ?2",
            [TABLE, KEY],
        )
    })
    .unwrap();
    let owed = |word: OwedWord| keep::Keep::on(&conn).note_get(word.note(), KEY).unwrap();

    with_run(
        &dir,
        None,
        None,
        |sessions| {
            sessions
                .expect_send()
                .times(1)
                .with(
                    eq(SESSION.parse::<prw_types::SessionId>().unwrap()),
                    function(|text: &str| text.contains("PRJ-3 is still open")),
                )
                .returning(|_, _| Ok(()));
        },
        |run| {
            prw_store::testhelp::TestDb::rename_table(&dir.db(), "states", "states_gone").unwrap();
            let lines = TellOwed { run }.all(&conn, &[]);
            prw_store::testhelp::TestDb::rename_table(&dir.db(), "states_gone", "states").unwrap();

            let waits = [
                "PRJ-2: the word to finish waits: its step could not be read: ",
                "PRJ-2: the word to go on waits: its step could not be read: ",
                "PRJ-2: the word to go on waits: its step could not be read: ",
            ];
            assert_eq!(lines.len(), waits.len(), "{lines:?}");
            for (line, start) in lines.iter().zip(waits) {
                assert!(line.starts_with(start), "{line}");
            }
            for word in OwedWord::ALL {
                assert_eq!(owed(word).as_deref(), Some("1"), "{word:?}");
            }

            TellOwed { run }.all(&conn, &[]);
            for word in OwedWord::ALL {
                assert_eq!(owed(word), None, "{word:?}");
            }
        },
    );

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_subtask_with_an_open_sibling_is_told_the_qa_note_is_not_its_own() {
    let (path, dir, conn) = subtask_with_open_sibling("finish-sibling");

    let line = with_run(
        &dir,
        None,
        None,
        |sessions| {
            sessions
                .expect_send()
                .times(1)
                .with(
                    eq(SESSION.parse::<prw_types::SessionId>().unwrap()),
                    function(|text: &str| text.contains("PRJ-3 is still open")),
                )
                .returning(|_, _| Ok(()));
        },
        |run| {
            TellOwed { run }
                .one(&conn, KEY, OwedWord::Finish)
                .map(OwedOutcome::line)
        },
    );

    assert!(line.is_some_and(|line| line.contains("told")));
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_failed_finish_send_keeps_the_note_and_tells_on_the_next_check() {
    let (path, dir, mut conn, reg) = setup("finish-err", true);
    let data = Read::kept(&conn);
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let calls_ref = std::sync::Arc::clone(&calls);

    with_run(
        &dir,
        None,
        None,
        |sessions| {
            sessions
                .expect_send()
                .times(2)
                .with(
                    eq(SESSION.parse::<prw_types::SessionId>().unwrap()),
                    function(|text: &str| text.contains("After the merge")),
                )
                .returning(move |_, _| {
                    if calls_ref.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                        Err(ClientError::NotRunning("gone".into()))
                    } else {
                        Ok(())
                    }
                });
        },
        |run| {
            let flow = Flow {
                run,
                reg: &reg,
                now: T0 + 120,
            };

            flow.follow(&mut conn, &data);
            assert_eq!(
                keep::Keep::on(&conn)
                    .note_get("owes-finish", KEY)
                    .unwrap()
                    .as_deref(),
                Some("1")
            );

            let second = flow.follow(&mut conn, &data);
            assert!(second
                .iter()
                .any(|line| line.contains("session PRJ-2-orders-build told")));
            assert_eq!(
                keep::Keep::on(&conn).note_get("owes-finish", KEY).unwrap(),
                None
            );

            flow.follow(&mut conn, &data);
        },
    );

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_merged_ticket_is_told_to_finish_also_when_it_is_a_teammates_by_then() {
    for (name, rows) in [
        (
            "finish-listed-teammates",
            json!([{"key": KEY, "title": "Fix it", "mine": false, "category": "indeterminate", "components": []}]),
        ),
        ("finish-not-listed", json!([])),
    ] {
        let (path, dir, mut conn, reg) = setup(name, true);
        let data = Read::kept(&conn);
        session_state(&conn, "waits_for_approval");
        with_run(
            &dir,
            None,
            None,
            |sessions| {
                sessions
                    .expect_send()
                    .times(1)
                    .with(
                        eq(SESSION.parse::<prw_types::SessionId>().unwrap()),
                        function(|text: &str| text.contains("After the merge")),
                    )
                    .returning(|_, _| Ok(()));
            },
            |run| {
                let flow = Flow {
                    run,
                    reg: &reg,
                    now: T0 + 120,
                };
                flow.follow(&mut conn, &data);
                assert_eq!(Ticket::of(&conn, KEY).step(), Some(Step::Finishing));

                session_state(&conn, "idle");
                let said = flow.follow(&mut conn, &json!({"rows": rows}));
                let told = "PRJ-2: finishing: session PRJ-2-orders-build told".to_string();
                assert!(said.contains(&told), "{name}: {said:?}");
            },
        );
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }
}

#[test]
fn a_finishing_ticket_with_an_owed_note_is_told_even_without_a_prior_act() {
    struct NoAct;
    impl crate::shell::Act for NoAct {
        fn act(&self, _conn: &mut Db, _action: &crate::decision::Action) -> Vec<String> {
            Vec::new()
        }
    }

    let (path, dir, mut conn, reg) = setup("finish-quit", true);
    let data = Read::kept(&conn);
    let prs = TicketPrs::read(&conn);
    let facts = crate::rules::flow::Facts {
        mine: true,
        done: false,
        prs: prs.of(KEY),
        unread_pr: None,
        blocker: None,
        claimed: false,
        on_it: None,
        reopened: None,
        asked_version: None,
        work: crate::rules::flow::WorkFlags {
            fixing: false,
            finishes: true,
            hand: false,
        },
        flags: crate::rules::flow::TicketFlags {
            strayed: false,
            parts: false,
            part_left: false,
        },
        plan: crate::rules::flow::PlanFlags {
            no_code: false,
            session_live: false,
            local_ran: false,
        },
    };
    let version = Ticket::of(&conn, KEY).version();
    let at = crate::rules::flow::At {
        key: KEY,
        step: Step::Pr,
        version,
    };
    let decision = facts.decide(&at, reg.table(TABLE).unwrap(), false);
    crate::shell::Shell {
        reg: &reg,
        now: T0 + 10,
    }
    .run(&mut conn, &decision, &NoAct)
    .unwrap();
    assert_eq!(Ticket::of(&conn, KEY).step(), Some(Step::Finishing));

    with_run(
        &dir,
        None,
        None,
        |sessions| {
            sessions
                .expect_send()
                .times(1)
                .with(
                    eq(SESSION.parse::<prw_types::SessionId>().unwrap()),
                    function(|text: &str| text.contains("After the merge")),
                )
                .returning(|_, _| Ok(()));
        },
        |run| {
            let flow = Flow {
                run,
                reg: &reg,
                now: T0 + 120,
            };
            let said = flow.follow(&mut conn, &data);
            assert!(said
                .iter()
                .any(|line| line.contains("session PRJ-2-orders-build told")));
            assert_eq!(
                keep::Keep::on(&conn).note_get("owes-finish", KEY).unwrap(),
                None
            );
        },
    );

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn resume_and_rework_wire_git_fetch_pr_stop_and_rollback() {
    let path =
        std::env::temp_dir().join(format!("prw-ticketrun-rework-wire-{}", std::process::id()));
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
        json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    prw_pr::register(&mut reg);
    Read::keep(
        &mut conn,
        Arc::new(
            json!({"rows": [{"key": "PRJ-2124", "title": "Reworking PR", "mine": true, "category": "indeterminate", "components": []}]}),
        ),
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
        state: "ended".into(),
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
    let branches = MockGitHost::new();
    let reg = Arc::new(reg);

    with_run(
        &dir,
        Some(&git),
        Some(&branches),
        |sessions| {
            sessions
                .expect_info()
                .returning(|id| Err(ClientError::NotRunning(id.to_string())));
            let starts = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
            let starts_ref = std::sync::Arc::clone(&starts);
            sessions
                .expect_start()
                .times(2)
                .returning(move |_, _, _, _| {
                    if starts_ref.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                        Ok(())
                    } else {
                        Err(prw_core::session::StartError::EndedAtOnce("boom".into()))
                    }
                });
        },
        |run| {
            run.stop_in(&reg, &Direct::on(&mut conn), "PRJ-2124", None, T0 + 10)
                .unwrap();
            assert_eq!(Ticket::of(&conn, "PRJ-2124").step(), Some(Step::Stopped));

            run.resume_rework_in(&Direct::on(&mut conn), &reg, "orders#904", T0 + 20)
                .unwrap();
            assert_eq!(Ticket::of(&conn, "PRJ-2124").step(), Some(Step::Build));

            run.stop_in(&reg, &Direct::on(&mut conn), "PRJ-2124", None, T0 + 30)
                .unwrap();
            conn.write(|tx| {
                tx.exec(
                    "UPDATE sessions SET state = 'ended' WHERE id = 'PRJ-2124-orders-build'",
                    [],
                )
            })
            .unwrap();
            let err = run
                .resume_rework_in(&Direct::on(&mut conn), &reg, "orders#904", T0 + 40)
                .unwrap_err();
            assert!(err.to_string().contains("boom"), "{err}");
            assert_eq!(Ticket::of(&conn, "PRJ-2124").step(), Some(Step::Stopped));
        },
    );

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

fn stopped_world(
    name: &str,
    words: &[(&str, &str)],
    kind: Kind,
    conversation: bool,
) -> (PathBuf, StateDir, Db, Arc<Registry>) {
    let path = std::env::temp_dir().join(format!("prw-ticketrun-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::env::set_var("HOME", &path);
    std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
    let folder = path.join("checkout");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(".git"), "gitdir: /fake").unwrap();
    if conversation {
        let project_name: String = folder
            .to_string_lossy()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let project = path.join("claude/projects").join(project_name);
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join("claude-stopped.jsonl"), "{}\n").unwrap();
    }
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
    prw_pr::register(&mut reg);
    Read::keep(
        &mut conn,
        Arc::new(
            json!({"rows": [{"key": KEY, "title": "Fix it", "mine": true, "category": "indeterminate", "components": []}]}),
        ),
    );
    for (event, by) in words {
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
        kind,
        key: prw_sessions::SessionKey::parse(KEY),
        host: Some(sid.clone()),
        folder: folder.display().to_string(),
        conversation: conversation.then(|| "claude-stopped".parse().unwrap()),
        state: "ended".into(),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &record, false).unwrap();
    session_state(&conn, "ended");
    (path, dir, conn, Arc::new(reg))
}

const BUILDING: [(&str, &str); 3] = [
    ("plan", "session:b"),
    ("written", "session:b"),
    ("build_it", "you"),
];

fn stop_and_resume(
    dir: &StateDir,
    conn: &mut Db,
    reg: &Arc<Registry>,
    start: Result<(), prw_core::session::StartError>,
    stop_first: bool,
) -> (Result<String, Error>, Vec<String>) {
    let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = std::sync::Arc::clone(&sent);
    let said = with_run(
        dir,
        None,
        None,
        move |sessions| {
            sessions
                .expect_info()
                .returning(|id| Err(ClientError::NotRunning(id.to_string())));
            let mut start = Some(start);
            sessions.expect_start().returning(move |_, _, _, command| {
                seen.lock().unwrap().push(command.join(" "));
                start.take().unwrap_or(Ok(()))
            });
        },
        |run| {
            if stop_first {
                run.stop_in(reg, &Direct::on(&mut *conn), KEY, None, T0 + 10)
                    .unwrap();
            }
            run.resume_in(reg, &Direct::on(&mut *conn), KEY, None, T0 + 20)
        },
    );
    let sent = sent.lock().unwrap().clone();
    (said, sent)
}

#[test]
fn a_ticket_stopped_in_build_resumes_in_build_and_its_session_has_its_next_word() {
    let (path, dir, mut conn, reg) = stopped_world("resume-build", &BUILDING, Kind::Build, true);
    let (said, _) = stop_and_resume(&dir, &mut conn, &reg, Ok(()), true);
    said.unwrap();
    let ticket = Ticket::of(&conn, KEY);
    assert_eq!(ticket.step(), Some(Step::Build));
    assert!(ticket.takes(&reg, StepEvent::Test, Who::Session("b")));
    assert_eq!(ticket.left(&conn), None);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_ticket_stopped_in_test_resumes_in_test() {
    let mut words = BUILDING.to_vec();
    words.push(("test", "session:b"));
    let (path, dir, mut conn, reg) = stopped_world("resume-test", &words, Kind::Build, true);
    stop_and_resume(&dir, &mut conn, &reg, Ok(()), true)
        .0
        .unwrap();
    assert_eq!(Ticket::of(&conn, KEY).step(), Some(Step::Test));
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_ticket_stopped_in_plan_resumes_in_plan() {
    let (path, dir, mut conn, reg) =
        stopped_world("resume-plan", &[("plan", "session:b")], Kind::Plan, true);
    stop_and_resume(&dir, &mut conn, &reg, Ok(()), true)
        .0
        .unwrap();
    assert_eq!(Ticket::of(&conn, KEY).step(), Some(Step::Plan));
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_resumed_build_session_hears_where_its_folder_moved() {
    let (path, dir, mut conn, reg) = stopped_world("resume-base", &BUILDING, Kind::Build, true);
    let ticket_key: prw_types::TicketKey = KEY.parse().unwrap();
    let notes = dir.ticket_work(&ticket_key);
    std::fs::create_dir_all(&notes).unwrap();
    std::fs::write(notes.join("plan.md"), "Base: gone\n").unwrap();
    Work {
        repo: "orders".into(),
        folder: path.join("checkout").display().to_string(),
        branch: String::new(),
    }
    .keep(&mut conn, KEY)
    .unwrap();
    let (_, sent) = stop_and_resume(&dir, &mut conn, &reg, Ok(()), true);
    let sent = sent.join("\n");
    assert!(
        sent.contains("Your folder was not put on origin/gone"),
        "{sent}"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_ticket_stopped_in_build_whose_session_has_no_conversation_resumes_in_read() {
    let (path, dir, mut conn, reg) = stopped_world("resume-none", &BUILDING, Kind::Build, false);
    Work {
        repo: "orders".into(),
        folder: path.join("checkout").display().to_string(),
        branch: String::new(),
    }
    .keep(&mut conn, KEY)
    .unwrap();
    stop_and_resume(&dir, &mut conn, &reg, Ok(()), true)
        .0
        .unwrap();
    assert_eq!(Ticket::of(&conn, KEY).step(), Some(Step::Read));
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_resume_that_cannot_start_keeps_the_step_it_left_for_the_next_resume() {
    let (path, dir, mut conn, reg) = stopped_world("resume-failed", &BUILDING, Kind::Build, true);
    let boom = prw_core::session::StartError::EndedAtOnce("boom".into());
    let (said, _) = stop_and_resume(&dir, &mut conn, &reg, Err(boom), true);
    assert!(said.unwrap_err().to_string().contains("boom"));
    let ticket = Ticket::of(&conn, KEY);
    assert_eq!(ticket.step(), Some(Step::Stopped));
    assert_eq!(ticket.left(&conn), Some(Step::Build));
    stop_and_resume(&dir, &mut conn, &reg, Ok(()), false)
        .0
        .unwrap();
    assert_eq!(Ticket::of(&conn, KEY).step(), Some(Step::Build));
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_stop_by_the_check_keeps_the_step_it_left() {
    let (path, _dir, mut conn, reg) = stopped_world("check-stop", &BUILDING, Kind::Build, true);
    Ticket::of(&conn, KEY)
        .advance(
            &mut conn,
            &reg,
            StepEvent::Stop,
            "no session",
            Who::Check,
            T0 + 5,
        )
        .unwrap();
    let ticket = Ticket::of(&conn, KEY);
    assert_eq!(ticket.step(), Some(Step::Stopped));
    assert_eq!(ticket.left(&conn), Some(Step::Build));
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn build_start_on_reopened_ticket_builds_from_new_plan_never_old_build() {
    let (path, dir, mut conn, reg) = setup("reopen-build", true);
    let folder = path.join("checkout");
    std::fs::create_dir_all(&folder).unwrap();
    let skill = dir.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
    std::env::set_var("HOME", &path);

    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = 'ended', began = ?1, since = ?1 WHERE id = ?2",
            prw_store::store::params![T0 + 200, SESSION],
        )
    })
    .unwrap();
    for (event, by, t) in [
        ("merged", "check", T0 + 250),
        ("delivered", "session:b", T0 + 255),
        ("in_jira", "check", T0 + 260),
        ("reopened", "check", T0 + 900),
        ("written", "session:p2", T0 + 1000),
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
        .send(&mut conn, &reg, t)
        .unwrap();
    }
    let work_dir = dir.ticket_work(&KEY.parse().unwrap());
    std::fs::create_dir_all(&work_dir).unwrap();
    std::fs::write(work_dir.join("plan.md"), "Repo: orders\n").unwrap();
    Work {
        repo: "orders".into(),
        folder: folder.display().to_string(),
        branch: format!("{KEY}-fix"),
    }
    .keep(&mut conn, KEY)
    .unwrap();
    let plan_sid: prw_types::SessionId = format!("{KEY}-orders-plan").parse().unwrap();
    let plan_rec = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse(KEY),
        host: Some(plan_sid.clone()),
        folder: folder.display().to_string(),
        conversation: "conv-new-plan".parse().ok(),
        began: T0 + 950,
        since: T0 + 950,
        ..Record::new(plan_sid.clone())
    };
    Record::claim(&mut conn, &plan_rec, false).unwrap();

    let reg = Arc::new(reg);
    with_run(
        &dir,
        None,
        None,
        |sessions| {
            sessions
                .expect_info()
                .returning(|id| Err(ClientError::NotRunning(id.to_string())));
            sessions.expect_end().times(1).returning(|_| Ok(()));
            sessions
                .expect_start()
                .times(1)
                .withf(|id, _job, _setup, command| {
                    id.as_str() != SESSION
                        && command.iter().any(|arg| arg.contains("conv-new-plan"))
                })
                .returning(|_, _, _, _| Ok(()));
        },
        |run| {
            let said = crate::buildstart::BuildStart {
                run,
                reg: &reg,
                key: KEY,
                who: Who::You,
                version: None,
                why: "Build it",
                now: T0 + 1010,
            }
            .start(&mut conn)
            .unwrap();
            assert!(said.contains("goes on from"), "{said}");
        },
    );

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn resume_on_stopped_reopened_ticket_ignores_old_merged_pr_and_checks_out_empty_folder() {
    let (path, dir, mut conn, reg) = setup("reopen-resume", true);
    let skill = dir.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
    std::env::set_var("HOME", &path);
    let clone = dir.checkouts().join(".repos").join("orders");
    std::fs::create_dir_all(clone.join(".git")).unwrap();

    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = 'ended', began = ?1, since = ?1 WHERE id = ?2",
            prw_store::store::params![T0 + 200, SESSION],
        )
    })
    .unwrap();
    for (event, by, t) in [
        ("merged", "check", T0 + 250),
        ("delivered", "session:b", T0 + 255),
        ("in_jira", "check", T0 + 260),
        ("reopened", "check", T0 + 900),
        ("stop", "you", T0 + 910),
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
        .send(&mut conn, &reg, t)
        .unwrap();
    }
    Work {
        repo: "orders".into(),
        folder: String::new(),
        branch: format!("{KEY}-fix"),
    }
    .keep(&mut conn, KEY)
    .unwrap();

    let target = dir.ticket_worktree(&"orders".parse().unwrap(), &KEY.parse().unwrap());
    let expected = target.display().to_string();
    let mut git = MockGit::new();
    git.expect_fetch()
        .times(1)
        .with(eq(clone.clone()), eq(Vec::<String>::new()))
        .returning(|_, _| Ok(()));
    git.expect_default_branch().returning(|_| "main".into());
    git.expect_prune_worktrees().return_const(());
    git.expect_add_worktree()
        .times(1)
        .with(eq(clone), eq(target.clone()), eq("origin/main"))
        .returning(|_, _, _| Ok(()));
    let branches = MockGitHost::new();
    let reg = Arc::new(reg);

    with_run(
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
                .withf(move |_id, _job, setup, _cmd| setup.dir.as_deref() == Some(target.as_path()))
                .returning(|_, _, _, _| Ok(()));
        },
        |run| {
            let said = run
                .resume_in(&reg, &Direct::on(&mut conn), KEY, None, T0 + 920)
                .unwrap();
            assert!(said.contains("started"), "{said}");
        },
    );

    assert_eq!(Work::of(&conn, KEY).unwrap().folder, expected);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

const PLANNED: [(&str, &str); 2] = [("plan", "session:b"), ("written", "session:b")];
const PLANNING: [(&str, &str); 1] = [("plan", "session:b")];
const UNREAD: &str = "PRJ-2-orders-unread";

fn stop_with_ends(
    dir: &StateDir,
    lane: &impl Lane,
    reg: &Arc<Registry>,
    ends: usize,
) -> Result<String, Error> {
    with_run(
        dir,
        None,
        None,
        |sessions| {
            sessions
                .expect_info()
                .returning(|id| Err(ClientError::NotRunning(id.to_string())));
            sessions.expect_end().times(ends).returning(|_| Ok(()));
        },
        |run| run.stop_in(reg, lane, KEY, None, T0 + 10),
    )
}

#[test]
fn stop_with_unread_sessions_says_so_and_changes_nothing_until_they_read_again() {
    let (path, dir, mut conn, reg) = stopped_world("stop-unread", &BUILDING, Kind::Build, false);
    session_state(&conn, "working");
    prw_store::testhelp::TestDb::rename_table(&dir.db(), "sessions", "sessions_gone").unwrap();

    let refused = stop_with_ends(&dir, &Direct::on(&mut conn), &reg, 0);

    assert!(
        refused
            .as_ref()
            .is_err_and(|why| why.to_string().contains("sessions could not be read")),
        "{refused:?}"
    );
    assert_eq!(Ticket::of(&conn, KEY).step(), Some(Step::Build));

    prw_store::testhelp::TestDb::rename_table(&dir.db(), "sessions_gone", "sessions").unwrap();
    stop_with_ends(&dir, &Direct::on(&mut conn), &reg, 1).unwrap();

    assert_eq!(Ticket::of(&conn, KEY).step(), Some(Step::Stopped));
    assert_eq!(Record::live(&conn).unwrap(), Vec::new());
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

struct AfterMove<'a> {
    lane: Direct<'a>,
    then: std::cell::Cell<Option<fn(&Db)>>,
}

impl Lane for AfterMove<'_> {
    fn read<T>(&self, job: impl FnOnce(&Db) -> T) -> Result<T, prw_sessions::Error> {
        self.lane.read(job)
    }

    fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, prw_sessions::Error> {
        let done = self.lane.write(job);
        if let Some(then) = self.then.take() {
            self.lane.read(then)?;
        }
        done
    }
}

#[test]
fn stop_ends_the_sessions_it_saw_when_they_cannot_be_read_after_the_move() {
    let (path, dir, mut conn, reg) =
        stopped_world("stop-unread-later", &BUILDING, Kind::Build, false);
    session_state(&conn, "working");
    let lane = AfterMove {
        lane: Direct::on(&mut conn),
        then: std::cell::Cell::new(Some(|conn| keep_unread_session(conn, UNREAD, KEY))),
    };

    stop_with_ends(&dir, &lane, &reg, 1).unwrap();

    assert_eq!(Ticket::of(&conn, KEY).step(), Some(Step::Stopped));
    assert_eq!(
        Record::get(&conn, &SESSION.parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_plan_does_not_begin_beside_a_session_that_cannot_be_read() {
    let (path, dir, mut conn, _) = stopped_world("begin-unread", &PLANNING, Kind::Plan, true);
    keep_unread_session(&conn, UNREAD, KEY);
    let row = json!({"key": KEY, "title": "Fix it", "mine": true});

    let begun = with_run(
        &dir,
        None,
        None,
        |sessions| {
            sessions
                .expect_info()
                .returning(|id| Err(ClientError::NotRunning(id.to_string())));
            sessions.expect_start().times(0);
        },
        |run| run.begin_plan_in(&Direct::on(&mut conn), KEY, &row),
    );

    assert!(
        begun
            .as_ref()
            .is_err_and(|why| why.to_string().contains(UNREAD)),
        "{begun:?}"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_word_to_a_ticket_with_an_unread_session_is_an_error_and_resumes_nothing() {
    let (path, dir, conn, _) = stopped_world("tell-unread", &BUILDING, Kind::Build, true);
    keep_unread_session(&conn, UNREAD, KEY);

    let told = with_run(
        &dir,
        None,
        None,
        |sessions| {
            sessions
                .expect_info()
                .returning(|id| Err(ClientError::NotRunning(id.to_string())));
            sessions.expect_start().times(0);
        },
        |run| run.tell(&conn, KEY, "one more thing").map(drop),
    );

    assert!(
        told.as_ref()
            .is_err_and(|why| why.to_string().contains(UNREAD)),
        "{told:?}"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_finish_word_is_said_not_told_while_the_sessions_cannot_be_read() {
    let (path, dir, conn, _) = setup("finish-unread", true);
    prw_store::testhelp::TestDb::rename_table(&dir.db(), "sessions", "sessions_gone").unwrap();

    let outcome = with_run(
        &dir,
        None,
        None,
        |_| {},
        |run| TellOwed { run }.one(&conn, KEY, OwedWord::Finish),
    );

    assert!(
        matches!(&outcome, Some(OwedOutcome::NotTold(line)) if line.contains("sessions could not be read")),
        "{:?}",
        outcome.map(OwedOutcome::line)
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

fn build_it(
    dir: &StateDir,
    conn: &mut Db,
    reg: &Arc<Registry>,
    setup_sessions: impl FnOnce(&mut MockSessions),
) -> Result<String, Error> {
    with_run(
        dir,
        None,
        None,
        |sessions| {
            sessions
                .expect_info()
                .returning(|id| Err(ClientError::NotRunning(id.to_string())));
            setup_sessions(sessions);
        },
        |run| {
            crate::buildstart::BuildStart {
                run,
                reg,
                key: KEY,
                who: Who::You,
                version: None,
                why: "Build it",
                now: T0 + 10,
            }
            .start(conn)
        },
    )
}

#[test]
fn build_it_beside_a_session_that_cannot_be_read_moves_nothing_and_starts_nothing() {
    let (path, dir, mut conn, reg) = stopped_world("build-unread", &PLANNED, Kind::Plan, true);
    keep_unread_session(&conn, UNREAD, KEY);

    let built = build_it(&dir, &mut conn, &reg, |sessions| {
        sessions.expect_start().times(0);
    });

    assert!(
        built
            .as_ref()
            .is_err_and(|why| why.to_string().contains(UNREAD)),
        "{built:?}"
    );
    assert_eq!(Ticket::of(&conn, KEY).step(), Some(Step::PlanReady));
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_build_that_could_not_start_stays_at_build_while_a_session_cannot_be_read() {
    let (path, dir, mut conn, reg) = stopped_world("back-unread", &PLANNED, Kind::Plan, true);
    let db = dir.db();

    let built = build_it(&dir, &mut conn, &reg, |sessions| {
        sessions
            .expect_start()
            .times(1)
            .returning(move |_, _, _, _| {
                keep_unread_session(&store::open(&db).unwrap(), UNREAD, KEY);
                Err(prw_core::session::StartError::EndedAtOnce("boom".into()))
            });
    });

    assert!(
        built
            .as_ref()
            .is_err_and(|why| why.to_string().contains("boom")),
        "{built:?}"
    );
    assert_eq!(Ticket::of(&conn, KEY).step(), Some(Step::Build));
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_build_goes_on_in_a_checkout_its_live_plan_session_was_just_closed_in() {
    let (path, dir, mut conn, reg) =
        stopped_world("build-beside-plan", &PLANNED, Kind::Build, true);
    let checkout = path.join("checkout");
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET began = ?1 WHERE id = ?2",
            prw_store::store::params![T0, SESSION],
        )
    })
    .unwrap();
    let plan = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse(KEY),
        folder: checkout.display().to_string(),
        since: T0 - 100,
        ..Record::new(format!("{KEY}-orders-plan").parse().unwrap())
    };
    Record::claim(&mut conn, &plan, false).unwrap();

    let built = build_it(&dir, &mut conn, &reg, |sessions| {
        sessions.expect_end().times(1).returning(|_| Ok(()));
        sessions
            .expect_start()
            .times(1)
            .withf(|id, _, _, _| id.as_str() == SESSION)
            .returning(|_, _, _, _| Ok(()));
    });

    assert_eq!(
        built.unwrap(),
        "PRJ-2: building, session PRJ-2-orders-build goes on"
    );
    assert_eq!(
        Record::get(&conn, &plan.id).unwrap().unwrap().state,
        "ended"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

fn with_plan_again_words<R>(
    dir: &StateDir,
    sends: usize,
    answer: fn() -> Result<(), ClientError>,
    run: impl FnOnce(&TicketRun<'_>) -> R,
) -> R {
    with_run(
        dir,
        None,
        None,
        |sessions| {
            sessions
                .expect_send()
                .times(sends)
                .with(
                    eq(SESSION.parse::<prw_types::SessionId>().unwrap()),
                    function(|text: &str| {
                        text.contains("Go on with the plan: the ticket is yours to work on again.")
                    }),
                )
                .returning(move |_, _| answer());
        },
        run,
    )
}

fn begin_plan_with_a_live_session(
    name: &str,
    answer: fn() -> Result<(), ClientError>,
) -> Result<String, Error> {
    let (path, dir, mut conn, _) = setup(name, true);
    session_state(&conn, "running");
    let said = with_plan_again_words(&dir, 1, answer, |run| {
        run.begin_plan_in(&Direct::on(&mut conn), KEY, &json!({"key": KEY}))
    });
    assert_eq!(plan_again_note(&conn), None);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    said
}

#[test]
fn a_live_session_is_told_to_go_on_when_its_ticket_is_yours_again() {
    let said = begin_plan_with_a_live_session("live-told", || Ok(()));
    assert_eq!(said.unwrap(), "PRJ-2: session PRJ-2-orders-build goes on");
}

const TOLD_AFTER: &str = "PRJ-2: yours again: session PRJ-2-orders-build waits for your approval in its window, told after";

fn plan_again_note(conn: &Db) -> Option<String> {
    keep::Keep::on(conn)
        .note_get("owes-plan-again", KEY)
        .unwrap()
}

fn plan_again_at_a_prompt(name: &str) -> (PathBuf, StateDir, Db, Arc<Registry>) {
    let (path, dir, mut conn, reg) = stopped_world(name, &PLANNING, Kind::Plan, true);
    session_state(&conn, "waits_for_approval");
    let said = with_plan_again_words(
        &dir,
        0,
        || Ok(()),
        |run| run.begin_plan_in(&Direct::on(&mut conn), KEY, &json!({"key": KEY})),
    );
    assert_eq!(said.unwrap(), TOLD_AFTER);
    assert!(plan_again_note(&conn).is_some());
    (path, dir, conn, reg)
}

#[test]
fn a_live_session_at_a_prompt_is_told_after_it() {
    let (path, dir, conn, _) = plan_again_at_a_prompt("live-waits");

    with_plan_again_words(
        &dir,
        1,
        || Ok(()),
        |run| {
            let owed = TellOwed { run };
            let row = json!({"key": KEY, "mine": true});
            let rows = [&row];
            assert_eq!(owed.all(&conn, &rows), [TOLD_AFTER]);
            assert!(plan_again_note(&conn).is_some());

            session_state(&conn, "running");
            assert_eq!(
                owed.all(&conn, &rows),
                ["PRJ-2: yours again: session PRJ-2-orders-build told"]
            );
            assert_eq!(plan_again_note(&conn), None);

            assert_eq!(owed.all(&conn, &rows), Vec::<String>::new());
        },
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

fn plan_again_dropped(name: &str, change: impl FnOnce(&mut Db, &Registry)) {
    let (path, dir, mut conn, reg) = plan_again_at_a_prompt(name);
    change(&mut conn, &reg);

    let row = json!({"key": KEY, "mine": true});
    let said = with_plan_again_words(
        &dir,
        0,
        || Ok(()),
        |run| TellOwed { run }.all(&conn, &[&row]),
    );

    assert_eq!(said, Vec::<String>::new());
    assert_eq!(plan_again_note(&conn), None);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_ticket_that_left_its_plan_owes_its_session_no_word_to_go_on_with_it() {
    plan_again_dropped("live-left-plan", |conn, reg| {
        session_state(conn, "running");
        Call {
            tbl: TABLE,
            key: KEY,
            event: "written",
            by: "session:b",
            version: None,
            why: Some("written"),
            job_kind: None,
        }
        .send(conn, reg, T0 + 10)
        .unwrap();
        assert_ne!(Ticket::of(conn, KEY).step(), Some(Step::Plan));
    });
}

#[test]
fn a_session_that_ended_at_its_prompt_is_owed_no_word() {
    plan_again_dropped("live-ended", |conn, _| session_state(conn, "ended"));
}

#[test]
fn a_live_session_that_cannot_be_told_is_an_error() {
    let said = begin_plan_with_a_live_session("live-fails", || {
        Err(ClientError::NotRunning(SESSION.into()))
    });
    assert!(said.is_err(), "{said:?}");
}

fn says_unread<T: std::fmt::Debug>(said: &Result<T, Error>) -> bool {
    said.as_ref()
        .is_err_and(|why| why.to_string().contains("sessions could not be read"))
}

fn keep_checkout(conn: &mut Db, path: &Path) {
    Work {
        repo: "orders".into(),
        folder: path.join("checkout").display().to_string(),
        branch: String::new(),
    }
    .keep(conn, KEY)
    .unwrap();
}

#[test]
fn resume_starts_nothing_while_the_last_session_cannot_be_read_then_goes_on_in_it() {
    let (path, dir, mut conn, reg) = stopped_world("resume-damaged", &BUILDING, Kind::Build, true);
    keep_checkout(&mut conn, &path);
    damage_session(&conn, SESSION);

    let (said, sent) = stop_and_resume(&dir, &mut conn, &reg, Ok(()), true);

    assert!(says_unread(&said), "{said:?}");
    assert_eq!(sent, Vec::<String>::new());
    assert_eq!(Ticket::of(&conn, KEY).step(), Some(Step::Stopped));

    mend_session(&conn, SESSION);
    let (said, sent) = stop_and_resume(&dir, &mut conn, &reg, Ok(()), false);

    assert_eq!(
        said.unwrap(),
        "PRJ-2: resumed, session PRJ-2-orders-build goes on"
    );
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(Ticket::of(&conn, KEY).step(), Some(Step::Build));
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_plan_does_not_begin_while_the_last_session_cannot_be_read() {
    let (path, dir, mut conn, _) = stopped_world("begin-damaged", &PLANNING, Kind::Plan, true);
    keep_checkout(&mut conn, &path);
    damage_session(&conn, SESSION);
    let row = json!({"key": KEY, "title": "Fix it", "mine": true});

    let begun = with_run(
        &dir,
        None,
        None,
        |sessions| {
            sessions
                .expect_info()
                .returning(|id| Err(ClientError::NotRunning(id.to_string())));
            sessions.expect_start().times(0);
        },
        |run| run.begin_plan_in(&Direct::on(&mut conn), KEY, &row),
    );

    assert!(says_unread(&begun), "{begun:?}");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn build_it_after_a_plan_session_that_cannot_be_read_starts_nothing_and_offers_resume() {
    let (path, dir, mut conn, reg) = stopped_world("build-damaged", &PLANNED, Kind::Plan, true);
    damage_session(&conn, SESSION);

    let built = build_it(&dir, &mut conn, &reg, |sessions| {
        sessions.expect_start().times(0);
    });

    assert_eq!(
        built.unwrap(),
        "PRJ-2: building; no session of PR Watch's is on it to go on"
    );
    assert_eq!(Ticket::of(&conn, KEY).step(), Some(Step::Build));
    let ended = crate::ended::Ended { state_dir: &dir };
    assert!(ended.line(&conn, &TicketPrs::read(&conn), KEY).is_some());
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn resume_of_a_pr_starts_no_new_plan_while_its_tickets_session_cannot_be_read() {
    let (path, dir, mut conn, reg) = stopped_world("rework-damaged", &BUILDING, Kind::Build, true);
    keep_checkout(&mut conn, &path);
    let picture = json!({"key": "orders#904", "ticket": KEY, "mine": true, "head": "abc1234"});
    keep::Keep::on(&conn)
        .put_picture(PR, "orders#904", T0, &picture.to_string())
        .unwrap();
    damage_session(&conn, SESSION);

    let resumed = with_run(
        &dir,
        None,
        None,
        |sessions| {
            sessions
                .expect_info()
                .returning(|id| Err(ClientError::NotRunning(id.to_string())));
            sessions.expect_start().times(0);
        },
        |run| run.resume_rework_in(&Direct::on(&mut conn), &reg, "orders#904", T0 + 20),
    );

    assert!(says_unread(&resumed), "{resumed:?}");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[cfg(unix)]
#[test]
fn stopped_ticket_resume_starts_fresh_agy_build_instead_of_resuming_claude_fallback() {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::{Arc, Mutex};

    let (path, dir, mut conn, reg) =
        stopped_world("resume-fallback-agy", &BUILDING, Kind::Build, false);
    keep_checkout(&mut conn, &path);
    let checkout = path.join("checkout");
    if !checkout.join(".git").exists() {
        std::fs::create_dir_all(checkout.join(".git")).unwrap();
    }
    let skill = dir.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();

    let fallback_id: prw_types::SessionId = "PRJ-2-orders-build-claude".parse().unwrap();
    let claude_conv = "conv-fallback-2";
    let slug: String = checkout
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let claude_dir = path.join("claude");
    std::fs::create_dir_all(claude_dir.join("projects").join(&slug)).unwrap();
    std::fs::write(
        claude_dir
            .join("projects")
            .join(&slug)
            .join(format!("{claude_conv}.jsonl")),
        "{}\n",
    )
    .unwrap();
    let prev_claude_dir = std::env::var_os("CLAUDE_CONFIG_DIR");
    std::env::set_var("CLAUDE_CONFIG_DIR", &claude_dir);

    let fallback = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse(KEY),
        job: "build".into(),
        host: Some(fallback_id.clone()),
        folder: checkout.display().to_string(),
        conversation: claude_conv.parse().ok(),
        cli: prw_core::cli::Cli::Claude,
        continued_from: Some(SESSION.parse().unwrap()),
        state: "ended".into(),
        since: T0 + 50,
        began: T0 + 50,
        ..Record::new(fallback_id.clone())
    };
    Record::claim(&mut conn, &fallback, false).unwrap();
    Record::set_state(&mut conn, &fallback_id, prw_sessions::Session::Ended).unwrap();
    Call {
        tbl: TABLE,
        key: KEY,
        event: "stop",
        by: "you",
        version: None,
        why: Some("stop"),
        job_kind: None,
    }
    .send(&mut conn, &reg, T0 + 60)
    .unwrap();
    Ticket::of(&conn, KEY)
        .keep_left(&conn, Step::Build)
        .unwrap();

    let bin = path.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    for (name, body) in [
        ("claude", "#!/bin/sh\necho '{\"loggedIn\":true}'\n"),
        ("agy", "#!/bin/sh\necho 'gemini-4-neon  Gemini Neon'\n"),
    ] {
        let p = bin.join(name);
        std::fs::write(&p, body).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    prw_core::cli::providers::Providers::clear_cache();

    prw_core::config::Settings::put(&dir, &["sessions", "cli"], json!("agy")).unwrap();
    prw_core::config::Settings::put(&dir, &["sessions", "usage_fallback"], json!(false)).unwrap();

    let cmds: Arc<Mutex<Vec<Vec<String>>>> = Arc::new(Mutex::new(Vec::new()));
    let cmds_in = Arc::clone(&cmds);
    let expected_dir = checkout.clone();
    let mut parts = RunParts::new();
    parts.sessions.expect_list().returning(Vec::new);
    parts
        .sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    parts
        .sessions
        .expect_start()
        .times(1)
        .withf(move |_id, _job, setup, cmd| {
            cmds_in.lock().unwrap().push(cmd.to_vec());
            setup.dir.as_deref() == Some(expected_dir.as_path())
        })
        .returning(|_, _, _, _| Ok(()));
    parts.programs = crate::runparts::programs_with("agy");
    let ticket_run = parts.run(&dir, None);

    let resumed = ticket_run.resume_in(&reg, &Direct::on(&mut conn), KEY, None, T0 + 100);

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    match prev_claude_dir {
        Some(v) => std::env::set_var("CLAUDE_CONFIG_DIR", v),
        None => std::env::remove_var("CLAUDE_CONFIG_DIR"),
    }
    prw_core::cli::providers::Providers::clear_cache();

    resumed.unwrap();
    let started_cmds = cmds.lock().unwrap();
    assert_eq!(started_cmds.len(), 1);
    assert!(
        !started_cmds[0].iter().any(|arg| arg == "--resume"),
        "must not invoke claude --resume: {:?}",
        started_cmds[0]
    );
    let live = Ticket::of(&conn, KEY).last_session(&conn).unwrap().unwrap();
    assert_eq!(live.cli, prw_core::cli::Cli::Agy);
    assert_ne!(live.id, fallback_id);
    assert_eq!(Ticket::of(&conn, KEY).step(), Some(Step::Build));

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn stopping_gated_ticket_preserves_resume_step_and_resumes_back() {
    use prw_core::state::State;

    let reopen = T0 + 3600;
    let conv_id = "00000000-0000-0000-0000-000000000090";
    for (resume_to, events) in [
        (Step::Plan, &[("plan", "session:b")][..]),
        (
            Step::Build,
            &[
                ("plan", "session:b"),
                ("written", "session:b"),
                ("build_it", "you"),
            ][..],
        ),
        (
            Step::Test,
            &[
                ("plan", "session:b"),
                ("written", "session:b"),
                ("build_it", "you"),
                ("test", "session:b"),
            ][..],
        ),
        (
            Step::Pr,
            &[
                ("plan", "session:b"),
                ("written", "session:b"),
                ("build_it", "you"),
                ("test", "session:b"),
                ("pr_opened", "session:b"),
            ][..],
        ),
    ] {
        let name = format!("stop-gated-{}", resume_to.def().id);
        let (path, dir, mut conn, reg) = setup(&name, false);
        let checkout = path.join("checkout");
        std::fs::create_dir_all(&checkout).unwrap();
        let prev_claude_dir = std::env::var_os("CLAUDE_CONFIG_DIR");
        let claude_dir = path.join("claude");
        let slug = checkout
            .to_string_lossy()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>();
        let conv_dir = claude_dir.join("projects").join(slug);
        std::fs::create_dir_all(&conv_dir).unwrap();
        std::fs::write(conv_dir.join(format!("{conv_id}.jsonl")), "{}\n").unwrap();
        std::env::set_var("CLAUDE_CONFIG_DIR", &claude_dir);

        let key = "PRJ-90";
        Read::keep(
            &mut conn,
            Arc::new(json!({
                "rows": [
                    {"key": key, "title": "Gated task", "mine": true, "category": "indeterminate", "components": []}
                ]
            })),
        );
        for &(event, by) in events {
            Call {
                tbl: TABLE,
                key,
                event,
                by,
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(&mut conn, &reg, T0)
            .unwrap();
        }
        let sid: prw_types::SessionId = format!("{key}-orders-build").parse().unwrap();
        let rec = Record {
            kind: if resume_to == Step::Plan {
                Kind::Plan
            } else {
                Kind::Build
            },
            key: prw_sessions::SessionKey::parse(key),
            folder: checkout.to_string_lossy().into_owned(),
            conversation: conv_id.parse().ok(),
            state: "ended".into(),
            cli: prw_core::cli::Cli::Claude,
            host: Some(sid.clone()),
            ..Record::new(sid.clone())
        };
        Record::claim(&mut conn, &rec, false).unwrap();
        Record::set_state(&mut conn, &sid, prw_sessions::Session::Ended).unwrap();
        Work {
            repo: "orders".into(),
            folder: checkout.to_string_lossy().into_owned(),
            branch: "PRJ-90-task".into(),
        }
        .keep(&mut conn, key)
        .unwrap();

        Ticket::of(&conn, key)
            .hold_for_gate(
                &mut conn,
                &reg,
                resume_to,
                &prw_sessions::Held {
                    limit: "5 h stop",
                    until: reopen,
                },
                T0 + 10,
            )
            .unwrap();
        assert_eq!(Ticket::of(&conn, key).step(), Some(Step::WaitingForGate));

        let reg_arc = Arc::new(reg);
        let mut parts = RunParts {
            programs: programs_with_claude(),
            ..RunParts::new()
        };
        parts.sessions.expect_list().returning(Vec::new);
        parts
            .sessions
            .expect_info()
            .returning(|id| Err(ClientError::NotRunning(id.to_string())));
        if resume_to != Step::Pr {
            parts
                .sessions
                .expect_start()
                .times(1)
                .returning(|_, _, _, _| Ok(()));
        }
        let run = parts.run(&dir, None);

        run.stop_in(&reg_arc, &Direct::on(&mut conn), key, None, T0 + 20)
            .unwrap();
        let stopped = Ticket::of(&conn, key);
        assert_eq!(stopped.step(), Some(Step::Stopped), "{resume_to:?}");
        assert_eq!(stopped.left(&conn), Some(resume_to), "{resume_to:?}");
        assert_eq!(stopped.gate(&conn).unwrap(), None, "{resume_to:?}");

        let resumed = run.resume_in(&reg_arc, &Direct::on(&mut conn), key, None, T0 + 30);
        match prev_claude_dir {
            Some(v) => std::env::set_var("CLAUDE_CONFIG_DIR", v),
            None => std::env::remove_var("CLAUDE_CONFIG_DIR"),
        }
        resumed.unwrap();
        assert_eq!(
            Ticket::of(&conn, key).step(),
            Some(resume_to),
            "{resume_to:?}"
        );
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }
}

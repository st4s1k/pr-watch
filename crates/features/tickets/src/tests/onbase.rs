use super::*;
use crate::runparts::RunParts;
use prw_types::fresh_dir;

fn moved(commits: usize, staged: bool) -> String {
    OnBase::Moved {
        base: "main".into(),
        short: "1dcfd1f".into(),
        commits,
        staged,
    }
    .line()
    .unwrap()
}

#[test]
fn a_moved_line_names_what_was_kept() {
    let head = "Your folder moved to origin/main at 1dcfd1f.";
    assert_eq!(moved(0, false), head);
    assert_eq!(
        moved(0, true),
        format!("{head} Your staged files are kept.")
    );
    assert_eq!(moved(1, false), format!("{head} 1 commit is kept."));
    assert_eq!(
        moved(1, true),
        format!("{head} 1 commit and your staged files are kept.")
    );
    assert_eq!(moved(2, false), format!("{head} 2 commits are kept."));
    assert_eq!(
        moved(2, true),
        format!("{head} 2 commits and your staged files are kept.")
    );
}

#[test]
fn put_moves_a_clean_folder_and_keeps_intent_to_add_when_carrying() {
    use mockall::predicate::eq;
    use prw_core::git::MockGit;
    use prw_store::store;

    let root = fresh_dir("prw-onbase-move");
    let dir = StateDir::new(&root);
    let mut conn = store::open(&dir.db()).unwrap();
    let folder = root.join("checkout");
    let work = Work {
        repo: "orders".into(),
        folder: folder.display().to_string(),
        branch: String::new(),
    };

    let mut git = MockGit::new();
    git.expect_intent_to_add()
        .times(1)
        .returning(|_| Ok(vec!["added.rs".into()]));
    git.expect_unstage_paths()
        .times(1)
        .with(eq(folder.clone()), eq(vec!["added.rs".to_string()]))
        .returning(|_, _| Ok(()));
    git.expect_fetch_prune().times(1).returning(|_| Ok(()));
    git.expect_resolve()
        .with(eq(folder.clone()), eq("origin/main"))
        .returning(|_, _| "abcdef123456".parse().ok());
    git.expect_head()
        .returning(|_| Ok("111111111111".parse().unwrap()));
    git.expect_is_ancestor().returning(|_, _, _| false);
    git.expect_rebasing().returning(|_| false);
    git.expect_files()
        .with(eq(folder.clone()), eq(Files::Tracked))
        .returning(|_, _| Ok(vec!["src/lib.rs".into()]));
    git.expect_cherry_ahead().returning(|_, _| Ok(true));
    git.expect_fork_point().returning(|_, _| Ok(None));
    let aside = prw_core::git::Aside::new("1111111".parse().unwrap());
    let returned = aside.clone();
    git.expect_set_aside()
        .withf(|_, what| *what == prw_core::git::SetAside::Tracked)
        .times(1)
        .returning(move |_, _| Ok(Some(returned.clone())));
    git.expect_rebase_onto()
        .times(1)
        .with(eq(folder.clone()), eq("origin/main"), eq(None))
        .returning(|_, _, _| Ok(()));
    git.expect_bring_back()
        .withf(move |_, back, with_index| *back == aside && *with_index)
        .times(1)
        .returning(|_, _, _| Ok(()));
    git.expect_short_sha()
        .with(eq(folder.clone()), eq("abcdef123456"))
        .returning(|_, _| Ok("abcdef1".parse().unwrap()));
    git.expect_count().returning(|_, _, _| Ok(1));
    git.expect_add_intent()
        .times(1)
        .with(eq(folder.clone()), eq(vec!["added.rs".to_string()]))
        .returning(|_, _| Ok(()));

    let got = OnBase::put(&work, &mut conn, Some(&git), "PRJ-1", "main", true);
    assert_eq!(
        got,
        OnBase::Moved {
            base: "main".into(),
            short: "abcdef1".into(),
            commits: 1,
            staged: true,
        }
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn put_aborts_conflicting_rebase_strips_recorded_preimage_and_warns_once_per_sha() {
    use prw_core::git::{Failed, MockGit};
    use prw_store::store;

    let root = fresh_dir("prw-onbase-fail");
    let dir = StateDir::new(&root);
    let mut conn = store::open(&dir.db()).unwrap();
    let folder = root.join("checkout");
    let work = Work {
        repo: "orders".into(),
        folder: folder.display().to_string(),
        branch: String::new(),
    };

    let make_git = || {
        let mut git = MockGit::new();
        git.expect_intent_to_add().returning(|_| Ok(Vec::new()));
        git.expect_fetch_prune().returning(|_| Ok(()));
        git.expect_resolve()
            .returning(|_, _| "beef1234".parse().ok());
        git.expect_head()
            .returning(|_| Ok("aaaa1111".parse().unwrap()));
        git.expect_is_ancestor().returning(|_, _, _| false);
        git.expect_rebasing().returning(|_| false);
        git.expect_files().returning(|_, _| Ok(Vec::new()));
        git.expect_cherry_ahead().returning(|_, _| Ok(true));
        git.expect_fork_point().returning(|_, _| Ok(None));
        git.expect_rebase_onto().returning(|_, _, _| {
            Err(Failed::Said(
                "CONFLICT in a.txt\nRecorded preimage for 'a.txt'".into(),
            ))
        });
        git.expect_short_sha()
            .returning(|_, _| Ok("aaaa111".parse().unwrap()));
        git.expect_rebase_abort().times(1).returning(|_| Ok(()));
        git
    };

    let first = OnBase::put(&work, &mut conn, Some(&make_git()), "PRJ-1", "main", true);
    let line = first.line().unwrap();
    assert!(line.contains("CONFLICT in a.txt"), "{line}");
    assert!(!line.contains("Recorded preimage"), "{line}");

    let second = OnBase::put(&work, &mut conn, Some(&make_git()), "PRJ-1", "main", true);
    assert_eq!(second, OnBase::Stayed);
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn put_reports_open_rebase_dirty_without_carry_missing_base_and_pop_clash() {
    use mockall::predicate::eq;
    use prw_core::git::{Failed, MockGit};
    use prw_store::store;

    let root = fresh_dir("prw-onbase-guards");
    let dir = StateDir::new(&root);
    let mut conn = store::open(&dir.db()).unwrap();
    let folder = root.join("checkout");
    let work = Work {
        repo: "orders".into(),
        folder: folder.display().to_string(),
        branch: String::new(),
    };

    let mut missing = MockGit::new();
    missing.expect_fetch_prune().returning(|_| Ok(()));
    missing.expect_resolve().returning(|_, _| None);
    let line = OnBase::put(&work, &mut conn, Some(&missing), "PRJ-1", "gone", false)
        .line()
        .unwrap();
    assert!(line.contains("gone is not a branch on origin"), "{line}");

    let mut rebasing = MockGit::new();
    rebasing.expect_fetch_prune().returning(|_| Ok(()));
    rebasing
        .expect_resolve()
        .returning(|_, _| "aaaa111".parse().ok());
    rebasing
        .expect_head()
        .returning(|_| Ok("0000111".parse().unwrap()));
    rebasing.expect_is_ancestor().returning(|_, _, _| false);
    rebasing.expect_rebasing().returning(|_| true);
    let line = OnBase::put(&work, &mut conn, Some(&rebasing), "PRJ-2", "main", false)
        .line()
        .unwrap();
    assert!(line.contains("A rebase is open in it"), "{line}");

    let mut dirty = MockGit::new();
    dirty.expect_fetch_prune().returning(|_| Ok(()));
    dirty
        .expect_resolve()
        .returning(|_, _| "aaaa222".parse().ok());
    dirty
        .expect_head()
        .returning(|_| Ok("0000111".parse().unwrap()));
    dirty.expect_is_ancestor().returning(|_, _, _| false);
    dirty.expect_rebasing().returning(|_| false);
    dirty
        .expect_files()
        .returning(|_, _| Ok(vec!["a.txt".into()]));
    let line = OnBase::put(&work, &mut conn, Some(&dirty), "PRJ-3", "main", false)
        .line()
        .unwrap();
    assert!(
        line.contains("It has a change that is not committed"),
        "{line}"
    );

    let mut clash = MockGit::new();
    clash
        .expect_intent_to_add()
        .returning(|_| Ok(vec!["new.txt".into()]));
    clash
        .expect_unstage_paths()
        .times(1)
        .returning(|_, _| Ok(()));
    clash.expect_fetch_prune().returning(|_| Ok(()));
    clash
        .expect_resolve()
        .returning(|_, _| "aaaa333".parse().ok());
    clash
        .expect_head()
        .returning(|_| Ok("0000999".parse().unwrap()));
    clash.expect_is_ancestor().returning(|_, _, _| false);
    clash.expect_rebasing().returning(|_| false);
    clash
        .expect_files()
        .returning(|_, _| Ok(vec!["big.txt".into()]));
    clash.expect_cherry_ahead().returning(|_, _| Ok(false));
    let aside = prw_core::git::Aside::new("2222222".parse().unwrap());
    let returned = aside.clone();
    clash
        .expect_set_aside()
        .withf(|_, what| *what == prw_core::git::SetAside::Tracked)
        .times(1)
        .returning(move |_, _| Ok(Some(returned.clone())));
    clash
        .expect_detach()
        .times(1)
        .with(eq(folder.clone()), eq("origin/main"))
        .returning(|_, _| Ok(()));
    let mut pops = 0;
    clash
        .expect_bring_back()
        .withf(move |_, back, with_index| *back == aside && *with_index)
        .times(2)
        .returning(move |_, _, _| {
            pops += 1;
            if pops == 1 {
                Err(Failed::Said("CONFLICT".into()))
            } else {
                Ok(())
            }
        });
    clash
        .expect_reset_hard_to()
        .times(1)
        .with(eq(folder.clone()), eq("0000999"))
        .returning(|_, _| Ok(()));
    clash
        .expect_add_intent()
        .times(1)
        .with(eq(folder), eq(vec!["new.txt".to_string()]))
        .returning(|_, _| Ok(()));
    let line = OnBase::put(&work, &mut conn, Some(&clash), "PRJ-4", "main", true)
        .line()
        .unwrap();
    assert!(
        line.contains("Its change does not fit on origin/main"),
        "{line}"
    );

    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

fn with_run<R>(
    dir: &StateDir,
    git: Option<&dyn prw_core::git::Git>,
    setup_sessions: impl FnOnce(&mut prw_core::sessions::MockSessions),
    run: impl FnOnce(&TicketRun<'_>) -> R,
) -> R {
    let mut parts = RunParts::new();
    setup_sessions(&mut parts.sessions);
    let ticket_run = TicketRun {
        git,
        ..parts.run(dir, None)
    };
    run(&ticket_run)
}

#[test]
fn follow_skips_mid_turn_and_tells_build_session_on_stop() {
    use mockall::predicate::{eq, function};
    use prw_core::state::table_of;
    use prw_store::door::Call;
    use prw_store::registry::Registry;
    use prw_store::store;

    let root = std::env::temp_dir().join(format!("prw-onbase-follow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = StateDir::new(&root);
    let work_dir = dir.ticket_work(&"PRJ-9".parse().unwrap());
    std::fs::create_dir_all(&work_dir).unwrap();
    std::fs::write(work_dir.join("plan.md"), "Base: main\n").unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<crate::step::Step>());
    for (event, by) in [
        ("plan", "session:b"),
        ("written", "session:b"),
        ("build_it", "you"),
    ] {
        Call {
            tbl: crate::flow::TABLE,
            key: "PRJ-9",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000_000)
        .unwrap();
    }
    Work {
        repo: "orders".into(),
        folder: root.join("checkout").display().to_string(),
        branch: String::new(),
    }
    .keep(&mut conn, "PRJ-9")
    .unwrap();
    let record = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse("PRJ-9"),
        host: Some("PRJ-9-orders-build".parse().unwrap()),
        event: "tool".into(),
        ..Record::new("PRJ-9-orders-build".parse().unwrap())
    };
    Record::claim(&mut conn, &record, false).unwrap();

    let untouched_git = RunParts::git(|_| {});
    let mid_lines = with_run(
        &dir,
        Some(&untouched_git),
        |_| {},
        |run| OnBase::follow(&mut conn, run, None),
    );
    assert_eq!(mid_lines, Vec::<String>::new());

    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET event = 'stop' WHERE id = ?1",
            ["PRJ-9-orders-build"],
        )
    })
    .unwrap();
    let git = RunParts::git(|git| {
        git.expect_intent_to_add().returning(|_| Ok(Vec::new()));
        git.expect_fetch_prune().returning(|_| Ok(()));
        git.expect_resolve()
            .returning(|_, _| "1234567890".parse().ok());
        git.expect_head()
            .returning(|_| Ok("0000000000".parse().unwrap()));
        git.expect_is_ancestor().returning(|_, _, _| false);
        git.expect_rebasing().returning(|_| false);
        git.expect_files().returning(|_, _| Ok(Vec::new()));
        git.expect_cherry_ahead().returning(|_, _| Ok(false));
        git.expect_detach().times(1).returning(|_, _| Ok(()));
        git.expect_short_sha()
            .returning(|_, _| Ok("1234567".parse().unwrap()));
        git.expect_count().returning(|_, _, _| Ok(0));
    });
    let sid: prw_types::SessionId = "PRJ-9-orders-build".parse().unwrap();
    let lines = with_run(
        &dir,
        Some(&git),
        |sessions| {
            sessions
                .expect_send()
                .times(1)
                .with(
                    eq(sid),
                    function(|text: &str| {
                        text.contains("Your folder moved to origin/main at 1234567.")
                    }),
                )
                .returning(|_, _| Ok(()));
        },
        |run| OnBase::follow(&mut conn, run, None),
    );
    assert_eq!(
        lines,
        vec!["PRJ-9: Your folder moved to origin/main at 1234567."]
    );

    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_kept_base_line_waits_at_a_prompt_and_is_told_once_after_it() {
    use mockall::predicate::{eq, function};
    use prw_store::store;

    let root = std::env::temp_dir().join(format!("prw-onbase-held-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = StateDir::new(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let record = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse("PRJ-9"),
        host: Some("PRJ-9-orders-build".parse().unwrap()),
        event: "stop".into(),
        ..Record::new("PRJ-9-orders-build".parse().unwrap())
    };
    Record::claim(&mut conn, &record, false).unwrap();
    let state = |conn: &Db, state: &str| {
        conn.write(|tx| {
            tx.exec(
                "UPDATE sessions SET state = ?1, event = 'stop'",
                prw_store::store::params![state],
            )
        })
        .unwrap();
    };
    state(&conn, "waits_for_approval");
    keep::Keep::on(&conn)
        .note_put(
            "ticket-base-held",
            "PRJ-9",
            "Your folder moved to origin/main at 1234567.",
        )
        .unwrap();
    let held = with_run(
        &dir,
        None,
        |sessions| {
            sessions
                .expect_send()
                .times(1)
                .with(
                    eq("PRJ-9-orders-build"
                        .parse::<prw_types::SessionId>()
                        .unwrap()),
                    function(|text: &str| {
                        text.contains("Your folder moved to origin/main at 1234567.")
                    }),
                )
                .returning(|_, _| Ok(()));
        },
        |run| {
            OnBase::follow(&mut conn, run, None);
            let held = keep::Keep::on(&conn)
                .note_get("ticket-base-held", "PRJ-9")
                .unwrap();
            state(&conn, "idle");
            OnBase::follow(&mut conn, run, None);
            OnBase::follow(&mut conn, run, None);
            held
        },
    );

    assert!(held.is_some());
    assert_eq!(
        keep::Keep::on(&conn)
            .note_get("ticket-base-held", "PRJ-9")
            .unwrap(),
        None
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_held_base_line_survives_approval_and_tool_events_until_idle() {
    use mockall::predicate::{eq, function};
    use prw_store::store;

    let root = std::env::temp_dir().join(format!("prw-onbase-events-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = StateDir::new(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let record = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse("PRJ-9"),
        host: Some("PRJ-9-orders-build".parse().unwrap()),
        event: "approval".into(),
        ..Record::new("PRJ-9-orders-build".parse().unwrap())
    };
    Record::claim(&mut conn, &record, false).unwrap();
    let set_session = |conn: &Db, state: &str, event: &str| {
        conn.write(|tx| {
            tx.exec(
                "UPDATE sessions SET state = ?1, event = ?2",
                prw_store::store::params![state, event],
            )
        })
        .unwrap();
    };
    keep::Keep::on(&conn)
        .note_put(
            "ticket-base-held",
            "PRJ-9",
            "Your folder moved to origin/main at 1234567.",
        )
        .unwrap();
    with_run(
        &dir,
        None,
        |sessions| {
            sessions
                .expect_send()
                .times(1)
                .with(
                    eq("PRJ-9-orders-build"
                        .parse::<prw_types::SessionId>()
                        .unwrap()),
                    function(|text: &str| {
                        text.contains("Your folder moved to origin/main at 1234567.")
                    }),
                )
                .returning(|_, _| Ok(()));
        },
        |run| {
            set_session(&conn, "waits_for_approval", "approval");
            OnBase::follow(&mut conn, run, None);
            assert!(keep::Keep::on(&conn)
                .note_get("ticket-base-held", "PRJ-9")
                .unwrap()
                .is_some());

            set_session(&conn, "working", "tool");
            OnBase::follow(&mut conn, run, None);
            assert!(keep::Keep::on(&conn)
                .note_get("ticket-base-held", "PRJ-9")
                .unwrap()
                .is_some());

            set_session(&conn, "idle", "idle");
            OnBase::follow(&mut conn, run, None);
            assert_eq!(
                keep::Keep::on(&conn)
                    .note_get("ticket-base-held", "PRJ-9")
                    .unwrap(),
                None
            );
        },
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_held_base_line_stays_while_working_with_no_live_session_and_clears_when_done() {
    use mockall::predicate::{eq, function};
    use prw_core::state::table_of;
    use prw_store::door::Call;
    use prw_store::registry::Registry;
    use prw_store::store;
    use prw_store::testhelp::TestDb;

    let root = std::env::temp_dir().join(format!("prw-onbase-step-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = StateDir::new(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<crate::step::Step>());
    for (event, by) in [
        ("plan", "session:b"),
        ("written", "session:b"),
        ("build_it", "you"),
    ] {
        Call {
            tbl: crate::flow::TABLE,
            key: "PRJ-9",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000_000)
        .unwrap();
    }
    for (event, by) in [("plan", "session:b"), ("all_merged", "check")] {
        Call {
            tbl: crate::flow::TABLE,
            key: "PRJ-10",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000_000)
        .unwrap();
    }
    keep::Keep::on(&conn)
        .note_put(
            "ticket-base-held",
            "PRJ-9@billing",
            "Your folder moved to origin/main at 1234567.",
        )
        .unwrap();
    keep::Keep::on(&conn)
        .note_put(
            "ticket-base-held",
            "PRJ-10",
            "Your folder moved to origin/main at 9999999.",
        )
        .unwrap();

    with_run(
        &dir,
        None,
        |sessions| {
            sessions
                .expect_send()
                .times(1)
                .with(
                    eq("PRJ-9-billing-build"
                        .parse::<prw_types::SessionId>()
                        .unwrap()),
                    function(|text: &str| {
                        text.contains("Your folder moved to origin/main at 1234567.")
                    }),
                )
                .returning(|_, _| Ok(()));
        },
        |run| {
            TestDb::rename_table(&dir.db(), "states", "states_gone").unwrap();
            OnBase::follow(&mut conn, run, None);
            TestDb::rename_table(&dir.db(), "states_gone", "states").unwrap();
            assert_eq!(
                keep::Keep::on(&conn)
                    .note_get("ticket-base-held", "PRJ-9@billing")
                    .unwrap()
                    .as_deref(),
                Some("Your folder moved to origin/main at 1234567.")
            );

            OnBase::follow(&mut conn, run, None);
            assert!(keep::Keep::on(&conn)
                .note_get("ticket-base-held", "PRJ-9@billing")
                .unwrap()
                .is_some());
            assert_eq!(
                keep::Keep::on(&conn)
                    .note_get("ticket-base-held", "PRJ-10")
                    .unwrap(),
                None
            );

            let record = Record {
                kind: Kind::Build,
                key: prw_sessions::SessionKey::parse("PRJ-9@billing"),
                host: Some("PRJ-9-billing-build".parse().unwrap()),
                ..Record::new("PRJ-9-billing-build".parse().unwrap())
            };
            Record::claim(&mut conn, &record, false).unwrap();
            conn.write(|tx| {
                tx.exec(
                    "UPDATE sessions SET state = 'idle', event = 'idle' WHERE id = ?1",
                    ["PRJ-9-billing-build"],
                )
            })
            .unwrap();
            OnBase::follow(&mut conn, run, None);
            assert_eq!(
                keep::Keep::on(&conn)
                    .note_get("ticket-base-held", "PRJ-9@billing")
                    .unwrap(),
                None
            );
        },
    );

    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_failed_base_line_send_is_held_and_sent_on_the_next_check() {
    use mockall::predicate::{eq, function};
    use prw_core::session::ClientError;
    use prw_core::state::table_of;
    use prw_store::door::Call;
    use prw_store::registry::Registry;
    use prw_store::store;

    let root = std::env::temp_dir().join(format!("prw-onbase-err-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = StateDir::new(&root);
    let work_dir = dir.ticket_work(&"PRJ-9".parse().unwrap());
    std::fs::create_dir_all(&work_dir).unwrap();
    std::fs::write(work_dir.join("plan.md"), "Base: main\n").unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<crate::step::Step>());
    for (event, by) in [
        ("plan", "session:b"),
        ("written", "session:b"),
        ("build_it", "you"),
    ] {
        Call {
            tbl: crate::flow::TABLE,
            key: "PRJ-9",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000_000)
        .unwrap();
    }
    Work {
        repo: "orders".into(),
        folder: root.join("checkout").display().to_string(),
        branch: String::new(),
    }
    .keep(&mut conn, "PRJ-9")
    .unwrap();
    let record = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse("PRJ-9"),
        host: Some("PRJ-9-orders-build".parse().unwrap()),
        ..Record::new("PRJ-9-orders-build".parse().unwrap())
    };
    Record::claim(&mut conn, &record, false).unwrap();
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = 'idle', event = 'stop' WHERE id = ?1",
            ["PRJ-9-orders-build"],
        )
    })
    .unwrap();

    let git_move = RunParts::git(|git_move| {
        git_move
            .expect_intent_to_add()
            .returning(|_| Ok(Vec::new()));
        git_move.expect_fetch_prune().returning(|_| Ok(()));
        git_move
            .expect_resolve()
            .returning(|_, _| "1234567890".parse().ok());
        git_move
            .expect_head()
            .returning(|_| Ok("0000000000".parse().unwrap()));
        git_move.expect_is_ancestor().returning(|_, _, _| false);
        git_move.expect_rebasing().returning(|_| false);
        git_move.expect_files().returning(|_, _| Ok(Vec::new()));
        git_move.expect_cherry_ahead().returning(|_, _| Ok(false));
        git_move.expect_detach().times(1).returning(|_, _| Ok(()));
        git_move
            .expect_short_sha()
            .returning(|_, _| Ok("1234567".parse().unwrap()));
        git_move.expect_count().returning(|_, _, _| Ok(0));
    });

    let sid: prw_types::SessionId = "PRJ-9-orders-build".parse().unwrap();
    with_run(
        &dir,
        Some(&git_move),
        |sessions_fail| {
            sessions_fail
                .expect_send()
                .times(1)
                .returning(|_, _| Err(ClientError::NotRunning("gone".into())));
        },
        |run| OnBase::follow(&mut conn, run, None),
    );
    assert_eq!(
        keep::Keep::on(&conn)
            .note_get("ticket-base-held", "PRJ-9")
            .unwrap()
            .as_deref(),
        Some("Your folder moved to origin/main at 1234567.")
    );

    let git_stayed = RunParts::git(|git_stayed| {
        git_stayed
            .expect_intent_to_add()
            .returning(|_| Ok(Vec::new()));
        git_stayed.expect_fetch_prune().returning(|_| Ok(()));
        git_stayed
            .expect_resolve()
            .returning(|_, _| "1234567890".parse().ok());
        git_stayed
            .expect_head()
            .returning(|_| Ok("1234567890".parse().unwrap()));
        git_stayed.expect_is_ancestor().returning(|_, _, _| true);
    });
    with_run(
        &dir,
        Some(&git_stayed),
        |sessions_ok| {
            sessions_ok
                .expect_send()
                .times(1)
                .with(
                    eq(sid),
                    function(|text: &str| {
                        text.contains("Your folder moved to origin/main at 1234567.")
                    }),
                )
                .returning(|_, _| Ok(()));
        },
        |run| OnBase::follow(&mut conn, run, None),
    );
    assert_eq!(
        keep::Keep::on(&conn)
            .note_get("ticket-base-held", "PRJ-9")
            .unwrap(),
        None
    );

    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn reset_hard_to_failure_names_reset_and_folder() {
    use prw_core::git::{Failed, MockGit};
    use prw_store::store;

    let root = fresh_dir("prw-onbase-reset");
    let dir = StateDir::new(&root);
    let mut conn = store::open(&dir.db()).unwrap();
    let folder = root.join("checkout");
    let work = Work {
        repo: "orders".into(),
        folder: folder.display().to_string(),
        branch: String::new(),
    };

    let mut git = MockGit::new();
    git.expect_intent_to_add().returning(|_| Ok(Vec::new()));
    git.expect_fetch_prune().returning(|_| Ok(()));
    git.expect_resolve()
        .returning(|_, _| "aaaa333".parse().ok());
    git.expect_head()
        .returning(|_| Ok("0000999".parse().unwrap()));
    git.expect_is_ancestor().returning(|_, _, _| false);
    git.expect_rebasing().returning(|_| false);
    git.expect_files()
        .returning(|_, _| Ok(vec!["big.txt".into()]));
    git.expect_cherry_ahead().returning(|_, _| Ok(false));
    let aside = prw_core::git::Aside::new("3333333".parse().unwrap());
    let returned = aside.clone();
    git.expect_set_aside()
        .withf(|_, what| *what == prw_core::git::SetAside::Tracked)
        .times(1)
        .returning(move |_, _| Ok(Some(returned.clone())));
    git.expect_detach().times(1).returning(|_, _| Ok(()));
    git.expect_bring_back()
        .withf(move |_, back, with_index| *back == aside && *with_index)
        .times(1)
        .returning(|_, _, _| Err(Failed::Said("CONFLICT".into())));
    git.expect_reset_hard_to()
        .times(1)
        .returning(|_, _| Err(Failed::Said("index.lock exists".into())));

    let line = OnBase::put(&work, &mut conn, Some(&git), "PRJ-5", "main", true)
        .line()
        .unwrap();
    drop(conn);
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        line.contains("reset_hard_to") && line.contains(&folder.display().to_string()),
        "{line}"
    );
}

#[test]
fn put_detaches_onto_amended_base_when_head_is_only_replaced_base_tip() {
    use mockall::predicate::eq;
    use mockall::Sequence;
    use prw_store::store;

    let root = fresh_dir("prw-onbase-amended-once");
    let dir = StateDir::new(&root);
    let mut conn = store::open(&dir.db()).unwrap();
    let folder = root.join("checkout");
    let work = Work {
        repo: "orders".into(),
        folder: folder.display().to_string(),
        branch: String::new(),
    };

    let aside = prw_core::git::Aside::new("4444444".parse().unwrap());
    let returned = aside.clone();
    let git = RunParts::git(|git| {
        let mut order = Sequence::new();
        git.expect_intent_to_add()
            .times(1)
            .returning(|_| Ok(vec!["untracked.rs".into()]));
        git.expect_unstage_paths()
            .times(1)
            .with(eq(folder.clone()), eq(vec!["untracked.rs".to_string()]))
            .returning(|_, _| Ok(()));
        git.expect_fetch_prune().times(1).returning(|_| Ok(()));
        git.expect_resolve()
            .with(eq(folder.clone()), eq("origin/feat-base"))
            .returning(|_, _| "bbbb22222222".parse().ok());
        git.expect_head()
            .returning(|_| Ok("aaaa11111111".parse().unwrap()));
        git.expect_is_ancestor().returning(|_, _, _| false);
        git.expect_fork_point()
            .with(eq(folder.clone()), eq("origin/feat-base"))
            .returning(|_, _| Ok(Some("aaaa11111111".parse().unwrap())));
        git.expect_rebasing().returning(|_| false);
        git.expect_files()
            .with(eq(folder.clone()), eq(Files::Tracked))
            .returning(|_, _| Ok(vec!["staged.rs".into(), "unstaged.rs".into()]));
        git.expect_cherry_ahead().returning(|_, _| Ok(true));
        git.expect_rebase_onto().times(0);
        git.expect_set_aside()
            .withf(|_, what| *what == prw_core::git::SetAside::Tracked)
            .times(1)
            .in_sequence(&mut order)
            .returning(move |_, _| Ok(Some(returned.clone())));
        git.expect_detach()
            .times(1)
            .in_sequence(&mut order)
            .with(eq(folder.clone()), eq("origin/feat-base"))
            .returning(|_, _| Ok(()));
        git.expect_bring_back()
            .withf(move |_, back, with_index| *back == aside && *with_index)
            .times(1)
            .in_sequence(&mut order)
            .returning(|_, _, _| Ok(()));
        git.expect_short_sha()
            .with(eq(folder.clone()), eq("bbbb22222222"))
            .returning(|_, _| Ok("bbbb222".parse().unwrap()));
        git.expect_count().returning(|_, _, _| Ok(0));
        git.expect_add_intent()
            .times(1)
            .with(eq(folder.clone()), eq(vec!["untracked.rs".to_string()]))
            .returning(|_, _| Ok(()));
    });

    let got = OnBase::put(&work, &mut conn, Some(&git), "PRJ-1", "feat-base", true);
    assert_eq!(
        got,
        OnBase::Moved {
            base: "feat-base".into(),
            short: "bbbb222".into(),
            commits: 0,
            staged: true,
        }
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn follow_detaches_and_tells_build_session_when_base_amended_twice() {
    use mockall::predicate::{eq, function};
    use mockall::Sequence;
    use prw_core::state::table_of;
    use prw_store::door::Call;
    use prw_store::registry::Registry;
    use prw_store::store;

    let root = fresh_dir("prw-onbase-amended-twice");
    let dir = StateDir::new(&root);
    let work_dir = dir.ticket_work(&"PRJ-12".parse().unwrap());
    std::fs::create_dir_all(&work_dir).unwrap();
    std::fs::write(work_dir.join("plan.md"), "Base: feat-base\n").unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<crate::step::Step>());
    for (event, by) in [
        ("plan", "session:b"),
        ("written", "session:b"),
        ("build_it", "you"),
    ] {
        Call {
            tbl: crate::flow::TABLE,
            key: "PRJ-12",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000_000)
        .unwrap();
    }
    let folder = root.join("checkout");
    Work {
        repo: "orders".into(),
        folder: folder.display().to_string(),
        branch: String::new(),
    }
    .keep(&mut conn, "PRJ-12")
    .unwrap();
    let record = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse("PRJ-12"),
        host: Some("PRJ-12-orders-build".parse().unwrap()),
        ..Record::new("PRJ-12-orders-build".parse().unwrap())
    };
    Record::claim(&mut conn, &record, false).unwrap();
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET state = 'idle', event = 'stop' WHERE id = ?1",
            ["PRJ-12-orders-build"],
        )
    })
    .unwrap();

    let aside = prw_core::git::Aside::new("5555555".parse().unwrap());
    let returned = aside.clone();
    let git = RunParts::git(|git| {
        let mut order = Sequence::new();
        git.expect_intent_to_add()
            .returning(|_| Ok(vec!["notes.txt".into()]));
        git.expect_unstage_paths().times(1).returning(|_, _| Ok(()));
        git.expect_fetch_prune().returning(|_| Ok(()));
        git.expect_resolve()
            .with(eq(folder.clone()), eq("origin/feat-base"))
            .returning(|_, _| "cccc33333333".parse().ok());
        git.expect_head()
            .returning(|_| Ok("aaaa11111111".parse().unwrap()));
        git.expect_is_ancestor().returning(|_, _, _| false);
        git.expect_fork_point()
            .with(eq(folder.clone()), eq("origin/feat-base"))
            .returning(|_, _| Ok(Some("aaaa11111111".parse().unwrap())));
        git.expect_rebasing().returning(|_| false);
        git.expect_files()
            .with(eq(folder.clone()), eq(Files::Tracked))
            .returning(|_, _| Ok(vec!["src/lib.rs".into()]));
        git.expect_cherry_ahead().returning(|_, _| Ok(true));
        git.expect_rebase_onto().times(0);
        git.expect_set_aside()
            .withf(|_, what| *what == prw_core::git::SetAside::Tracked)
            .times(1)
            .in_sequence(&mut order)
            .returning(move |_, _| Ok(Some(returned.clone())));
        git.expect_detach()
            .times(1)
            .in_sequence(&mut order)
            .with(eq(folder.clone()), eq("origin/feat-base"))
            .returning(|_, _| Ok(()));
        git.expect_bring_back()
            .withf(move |_, back, with_index| *back == aside && *with_index)
            .times(1)
            .in_sequence(&mut order)
            .returning(|_, _, _| Ok(()));
        git.expect_short_sha()
            .with(eq(folder.clone()), eq("cccc33333333"))
            .returning(|_, _| Ok("cccc333".parse().unwrap()));
        git.expect_count().returning(|_, _, _| Ok(0));
        git.expect_add_intent()
            .times(1)
            .with(eq(folder.clone()), eq(vec!["notes.txt".to_string()]))
            .returning(|_, _| Ok(()));
    });
    let sid: prw_types::SessionId = "PRJ-12-orders-build".parse().unwrap();
    let lines = with_run(
        &dir,
        Some(&git),
        |sessions| {
            sessions
                .expect_send()
                .times(1)
                .with(
                    eq(sid),
                    function(|text: &str| {
                        text.contains("Your folder moved to origin/feat-base at cccc333.")
                    }),
                )
                .returning(|_, _| Ok(()));
        },
        |run| OnBase::follow(&mut conn, run, None),
    );
    assert_eq!(
        lines,
        vec![
            "PRJ-12: Your folder moved to origin/feat-base at cccc333. Your staged files are kept."
        ]
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn put_rolls_back_when_amended_base_clashes_with_changed_file() {
    use mockall::predicate::eq;
    use prw_core::git::Failed;
    use prw_store::store;

    let root = fresh_dir("prw-onbase-amended-clash");
    let dir = StateDir::new(&root);
    let mut conn = store::open(&dir.db()).unwrap();
    let folder = root.join("checkout");
    let work = Work {
        repo: "orders".into(),
        folder: folder.display().to_string(),
        branch: String::new(),
    };

    let aside = prw_core::git::Aside::new("6666666".parse().unwrap());
    let returned = aside.clone();
    let git = RunParts::git(|git| {
        git.expect_intent_to_add().returning(|_| Ok(Vec::new()));
        git.expect_fetch_prune().returning(|_| Ok(()));
        git.expect_resolve()
            .with(eq(folder.clone()), eq("origin/feat-base"))
            .returning(|_, _| "bbbb22222222".parse().ok());
        git.expect_head()
            .returning(|_| Ok("aaaa11111111".parse().unwrap()));
        git.expect_is_ancestor().returning(|_, _, _| false);
        git.expect_fork_point()
            .with(eq(folder.clone()), eq("origin/feat-base"))
            .returning(|_, _| Ok(Some("aaaa11111111".parse().unwrap())));
        git.expect_rebasing().returning(|_| false);
        git.expect_files()
            .with(eq(folder.clone()), eq(Files::Tracked))
            .returning(|_, _| Ok(vec!["shared.rs".into()]));
        git.expect_cherry_ahead().returning(|_, _| Ok(true));
        git.expect_rebase_onto().times(0);
        git.expect_set_aside()
            .withf(|_, what| *what == prw_core::git::SetAside::Tracked)
            .times(1)
            .returning(move |_, _| Ok(Some(returned.clone())));
        git.expect_detach()
            .times(1)
            .with(eq(folder.clone()), eq("origin/feat-base"))
            .returning(|_, _| Ok(()));
        let mut pops = 0;
        git.expect_bring_back()
            .withf(move |_, back, with_index| *back == aside && *with_index)
            .times(2)
            .returning(move |_, _, _| {
                pops += 1;
                if pops == 1 {
                    Err(Failed::Said("CONFLICT in shared.rs".into()))
                } else {
                    Ok(())
                }
            });
        git.expect_reset_hard_to()
            .times(1)
            .with(eq(folder.clone()), eq("aaaa11111111"))
            .returning(|_, _| Ok(()));
    });

    let got = OnBase::put(&work, &mut conn, Some(&git), "PRJ-13", "feat-base", true);
    let line = got.line().unwrap();
    assert!(
        matches!(got, OnBase::NotMoved { .. })
            && line.contains("Its change does not fit on origin/feat-base"),
        "{line}"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn put_still_rebases_when_worktree_has_own_commit_on_replaced_base_tip() {
    use mockall::predicate::eq;
    use prw_store::store;

    let root = fresh_dir("prw-onbase-own-commit");
    let dir = StateDir::new(&root);
    let mut conn = store::open(&dir.db()).unwrap();
    let folder = root.join("checkout");
    let work = Work {
        repo: "orders".into(),
        folder: folder.display().to_string(),
        branch: String::new(),
    };

    let git = RunParts::git(|git| {
        git.expect_intent_to_add().returning(|_| Ok(Vec::new()));
        git.expect_fetch_prune().returning(|_| Ok(()));
        git.expect_resolve()
            .with(eq(folder.clone()), eq("origin/feat-base"))
            .returning(|_, _| "bbbb22222222".parse().ok());
        git.expect_head()
            .returning(|_| Ok("dddd44444444".parse().unwrap()));
        git.expect_is_ancestor().returning(|_, _, _| false);
        git.expect_fork_point()
            .with(eq(folder.clone()), eq("origin/feat-base"))
            .returning(|_, _| Ok(Some("aaaa11111111".parse().unwrap())));
        git.expect_rebasing().returning(|_| false);
        git.expect_files()
            .with(eq(folder.clone()), eq(Files::Tracked))
            .returning(|_, _| Ok(Vec::new()));
        git.expect_cherry_ahead().returning(|_, _| Ok(true));
        git.expect_detach().times(0);
        git.expect_rebase_onto()
            .times(1)
            .with(eq(folder.clone()), eq("origin/feat-base"), eq(None))
            .returning(|_, _, _| Ok(()));
        git.expect_short_sha()
            .with(eq(folder.clone()), eq("bbbb22222222"))
            .returning(|_, _| Ok("bbbb222".parse().unwrap()));
        git.expect_count().returning(|_, _, _| Ok(1));
    });

    let got = OnBase::put(&work, &mut conn, Some(&git), "PRJ-14", "feat-base", true);
    assert_eq!(
        got,
        OnBase::Moved {
            base: "feat-base".into(),
            short: "bbbb222".into(),
            commits: 1,
            staged: false,
        }
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

fn seed_ready_build(
    dir: &StateDir,
    conn: &mut Db,
    key: &str,
    repo: &str,
    base: &str,
    folder: &std::path::Path,
) -> prw_types::SessionId {
    use prw_core::state::table_of;
    use prw_store::door::Call;
    use prw_store::registry::Registry;

    let work_dir = dir.ticket_work(&key.parse().unwrap());
    std::fs::create_dir_all(&work_dir).unwrap();
    std::fs::write(work_dir.join("plan.md"), format!("Base: {base}\n")).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<crate::step::Step>());
    for (event, by) in [
        ("plan", "session:b"),
        ("written", "session:b"),
        ("build_it", "you"),
    ] {
        Call {
            tbl: crate::flow::TABLE,
            key,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(conn, &reg, 1_000_000)
        .unwrap();
    }
    Work {
        repo: repo.into(),
        folder: folder.display().to_string(),
        branch: String::new(),
    }
    .keep(conn, key)
    .unwrap();
    let sid: prw_types::SessionId = format!("{key}-{repo}-build").parse().unwrap();
    let record = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse(key),
        host: Some(sid.clone()),
        event: "stop".into(),
        ..Record::new(sid.clone())
    };
    Record::claim(conn, &record, false).unwrap();
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET event = 'stop' WHERE id = ?1",
            [sid.as_str()],
        )
    })
    .unwrap();
    sid
}

#[test]
fn follow_skips_fetch_when_main_is_unmoved_and_head_holds_it() {
    use mockall::predicate::eq;
    use prw_store::store;

    let root = fresh_dir("prw-onbase-unmoved");
    let dir = StateDir::new(&root);
    let mut conn = store::open(&dir.db()).unwrap();
    let folder = root.join("checkout");
    seed_ready_build(&dir, &mut conn, "PRJ-20", "orders", "main", &folder);

    let sha: CommitSha = "aaaa11112222".parse().unwrap();
    let main_shas = HashMap::from([("orders".to_string(), sha.clone())]);

    let git = RunParts::git(|git| {
        git.expect_fetch_prune().times(0);
        git.expect_intent_to_add().times(0);
        git.expect_unstage_paths().times(0);
        git.expect_resolve()
            .times(1)
            .with(eq(folder.clone()), eq("origin/main"))
            .returning(move |_, _| Some(sha.clone()));
        git.expect_is_ancestor()
            .times(1)
            .with(eq(folder.clone()), eq("origin/main"), eq("HEAD"))
            .returning(|_, _, _| true);
    });

    let lines = with_run(
        &dir,
        Some(&git),
        |_| {},
        |run| OnBase::follow(&mut conn, run, Some(&main_shas)),
    );
    assert_eq!(lines, Vec::<String>::new());
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn follow_fetches_and_moves_when_main_moved() {
    use mockall::predicate::{eq, function};
    use prw_store::store;

    let root = fresh_dir("prw-onbase-moved");
    let dir = StateDir::new(&root);
    let mut conn = store::open(&dir.db()).unwrap();
    let folder = root.join("checkout");
    let sid = seed_ready_build(&dir, &mut conn, "PRJ-21", "orders", "main", &folder);

    let old_sha: CommitSha = "aaaa11112222".parse().unwrap();
    let new_sha: CommitSha = "bbbb33334444".parse().unwrap();
    let main_shas = HashMap::from([("orders".to_string(), new_sha.clone())]);

    let mut resolves = 0;
    let git = RunParts::git(|git| {
        git.expect_resolve()
            .with(eq(folder.clone()), eq("origin/main"))
            .returning(move |_, _| {
                resolves += 1;
                if resolves == 1 {
                    Some(old_sha.clone())
                } else {
                    Some(new_sha.clone())
                }
            });
        git.expect_intent_to_add().returning(|_| Ok(Vec::new()));
        git.expect_fetch_prune().times(1).returning(|_| Ok(()));
        git.expect_head()
            .returning(|_| Ok("aaaa11112222".parse().unwrap()));
        git.expect_is_ancestor().returning(|_, _, _| false);
        git.expect_rebasing().returning(|_| false);
        git.expect_files().returning(|_, _| Ok(Vec::new()));
        git.expect_cherry_ahead().returning(|_, _| Ok(false));
        git.expect_detach().times(1).returning(|_, _| Ok(()));
        git.expect_short_sha()
            .returning(|_, _| Ok("bbbb333".parse().unwrap()));
        git.expect_count().returning(|_, _, _| Ok(0));
    });

    let lines = with_run(
        &dir,
        Some(&git),
        |sessions| {
            sessions
                .expect_send()
                .times(1)
                .with(
                    eq(sid),
                    function(|msg: &str| {
                        msg.contains("Your folder moved to origin/main at bbbb333.")
                    }),
                )
                .returning(|_, _| Ok(()));
        },
        |run| OnBase::follow(&mut conn, run, Some(&main_shas)),
    );
    assert_eq!(lines.len(), 1);
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn follow_fetches_when_repo_unlisted_base_is_not_main_or_head_is_behind() {
    use mockall::predicate::{eq, function};
    use prw_store::store;

    let sha: CommitSha = "aaaa11112222".parse().unwrap();
    let main_shas = HashMap::from([("orders".to_string(), sha.clone())]);

    {
        let root = fresh_dir("prw-onbase-unlisted");
        let dir = StateDir::new(&root);
        let mut conn = store::open(&dir.db()).unwrap();
        let folder = root.join("checkout");
        seed_ready_build(&dir, &mut conn, "PRJ-22", "billing", "main", &folder);

        let sha_copy = sha.clone();
        let git = RunParts::git(|git| {
            git.expect_intent_to_add().returning(|_| Ok(Vec::new()));
            git.expect_fetch_prune().times(1).returning(|_| Ok(()));
            git.expect_resolve()
                .returning(move |_, _| Some(sha_copy.clone()));
            git.expect_head()
                .returning(|_| Ok("aaaa11112222".parse().unwrap()));
            git.expect_is_ancestor().returning(|_, _, _| true);
        });
        let lines = with_run(
            &dir,
            Some(&git),
            |_| {},
            |run| OnBase::follow(&mut conn, run, Some(&main_shas)),
        );
        assert_eq!(lines, Vec::<String>::new());
        drop(conn);
        let _ = std::fs::remove_dir_all(root);
    }

    {
        let root = fresh_dir("prw-onbase-other-branch");
        let dir = StateDir::new(&root);
        let mut conn = store::open(&dir.db()).unwrap();
        let folder = root.join("checkout");
        seed_ready_build(&dir, &mut conn, "PRJ-23", "orders", "release", &folder);

        let sha_copy = sha.clone();
        let git = RunParts::git(|git| {
            git.expect_intent_to_add().returning(|_| Ok(Vec::new()));
            git.expect_fetch_prune().times(1).returning(|_| Ok(()));
            git.expect_resolve()
                .with(eq(folder.clone()), eq("origin/release"))
                .returning(move |_, _| Some(sha_copy.clone()));
            git.expect_head()
                .returning(|_| Ok("aaaa11112222".parse().unwrap()));
            git.expect_is_ancestor().returning(|_, _, _| true);
        });
        let lines = with_run(
            &dir,
            Some(&git),
            |_| {},
            |run| OnBase::follow(&mut conn, run, Some(&main_shas)),
        );
        assert_eq!(lines, Vec::<String>::new());
        drop(conn);
        let _ = std::fs::remove_dir_all(root);
    }

    {
        let root = fresh_dir("prw-onbase-head-behind");
        let dir = StateDir::new(&root);
        let mut conn = store::open(&dir.db()).unwrap();
        let folder = root.join("checkout");
        let sid = seed_ready_build(&dir, &mut conn, "PRJ-24", "orders", "main", &folder);

        let sha_copy = sha.clone();
        let git = RunParts::git(|git| {
            git.expect_resolve()
                .with(eq(folder.clone()), eq("origin/main"))
                .returning(move |_, _| Some(sha_copy.clone()));
            git.expect_is_ancestor().returning(|_, _, _| false);
            git.expect_intent_to_add().returning(|_| Ok(Vec::new()));
            git.expect_fetch_prune().times(1).returning(|_| Ok(()));
            git.expect_head()
                .returning(|_| Ok("000011112222".parse().unwrap()));
            git.expect_rebasing().returning(|_| false);
            git.expect_files().returning(|_, _| Ok(Vec::new()));
            git.expect_cherry_ahead().returning(|_, _| Ok(false));
            git.expect_detach().times(1).returning(|_, _| Ok(()));
            git.expect_short_sha()
                .returning(|_, _| Ok("aaaa111".parse().unwrap()));
            git.expect_count().returning(|_, _, _| Ok(0));
        });
        let lines = with_run(
            &dir,
            Some(&git),
            |sessions| {
                sessions
                    .expect_send()
                    .times(1)
                    .with(
                        eq(sid),
                        function(|msg: &str| {
                            msg.contains("Your folder moved to origin/main at aaaa111.")
                        }),
                    )
                    .returning(|_, _| Ok(()));
            },
            |run| OnBase::follow(&mut conn, run, Some(&main_shas)),
        );
        assert_eq!(lines.len(), 1);
        drop(conn);
        let _ = std::fs::remove_dir_all(root);
    }
}

#[test]
fn follow_fetches_only_moved_repo_across_two_waiting_sessions() {
    use mockall::predicate::eq;
    use prw_store::store;

    let root = fresh_dir("prw-onbase-two-repos");
    let dir = StateDir::new(&root);
    let mut conn = store::open(&dir.db()).unwrap();
    let folder_a = root.join("checkout-a");
    let folder_b = root.join("checkout-b");
    seed_ready_build(&dir, &mut conn, "PRJ-25", "orders", "main", &folder_a);
    let sid_b = seed_ready_build(&dir, &mut conn, "PRJ-26", "billing", "main", &folder_b);

    let sha_a: CommitSha = "aaaa11112222".parse().unwrap();
    let old_b: CommitSha = "bbbb11112222".parse().unwrap();
    let new_b: CommitSha = "cccc33334444".parse().unwrap();
    let main_shas = HashMap::from([
        ("orders".to_string(), sha_a.clone()),
        ("billing".to_string(), new_b.clone()),
    ]);

    let mut b_resolves = 0;
    let folder_a_cmp = folder_a.clone();
    let git = RunParts::git(|git| {
        git.expect_resolve().returning(move |folder, _| {
            if folder == folder_a_cmp {
                Some(sha_a.clone())
            } else {
                b_resolves += 1;
                if b_resolves == 1 {
                    Some(old_b.clone())
                } else {
                    Some(new_b.clone())
                }
            }
        });
        let folder_a_anc = folder_a.clone();
        git.expect_is_ancestor()
            .returning(move |folder, _, _| folder == folder_a_anc);
        git.expect_intent_to_add().returning(|_| Ok(Vec::new()));
        git.expect_fetch_prune()
            .times(1)
            .with(eq(folder_b.clone()))
            .returning(|_| Ok(()));
        git.expect_head()
            .returning(|_| Ok("bbbb11112222".parse().unwrap()));
        git.expect_rebasing().returning(|_| false);
        git.expect_files().returning(|_, _| Ok(Vec::new()));
        git.expect_cherry_ahead().returning(|_, _| Ok(false));
        git.expect_detach().times(1).returning(|_, _| Ok(()));
        git.expect_short_sha()
            .returning(|_, _| Ok("cccc333".parse().unwrap()));
        git.expect_count().returning(|_, _, _| Ok(0));
    });

    let lines = with_run(
        &dir,
        Some(&git),
        |sessions| {
            sessions
                .expect_send()
                .times(1)
                .with(eq(sid_b), mockall::predicate::always())
                .returning(|_, _| Ok(()));
        },
        |run| OnBase::follow(&mut conn, run, Some(&main_shas)),
    );
    assert_eq!(lines.len(), 1);
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

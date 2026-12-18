use super::*;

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

    let root = std::env::temp_dir().join(format!("prw-onbase-move-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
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

    let root = std::env::temp_dir().join(format!("prw-onbase-fail-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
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

    let root = std::env::temp_dir().join(format!("prw-onbase-guards-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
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

#[test]
fn follow_skips_mid_turn_and_tells_build_session_on_stop() {
    use mockall::predicate::{eq, function};
    use prw_core::cli::provider::MockProvider;
    use prw_core::git::MockGit;
    use prw_core::notifier::MockNotifier;
    use prw_core::programs::MockPrograms;
    use prw_core::sessions::MockSessions;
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

    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let untouched_sessions = MockSessions::new();
    let untouched_git = MockGit::new();
    let run_mid = TicketRun {
        state_dir: &dir,
        sessions: &untouched_sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: Some(&untouched_git),
        branches: None,
        reads: None,
    };
    assert_eq!(OnBase::follow(&mut conn, &run_mid), Vec::<String>::new());

    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET event = 'stop' WHERE id = ?1",
            ["PRJ-9-orders-build"],
        )
    })
    .unwrap();
    let mut git = MockGit::new();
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
    let mut sessions = MockSessions::new();
    let sid: prw_types::SessionId = "PRJ-9-orders-build".parse().unwrap();
    sessions
        .expect_send()
        .times(1)
        .with(
            eq(sid),
            function(|text: &str| text.contains("Your folder moved to origin/main at 1234567.")),
        )
        .returning(|_, _| Ok(()));
    let run_stop = TicketRun {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: Some(&git),
        branches: None,
        reads: None,
    };
    let lines = OnBase::follow(&mut conn, &run_stop);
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
    use prw_core::cli::provider::MockProvider;
    use prw_core::notifier::MockNotifier;
    use prw_core::programs::MockPrograms;
    use prw_core::sessions::MockSessions;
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
    let mut sessions = MockSessions::new();
    sessions
        .expect_send()
        .times(1)
        .with(
            eq("PRJ-9-orders-build"
                .parse::<prw_types::SessionId>()
                .unwrap()),
            function(|text: &str| text.contains("Your folder moved to origin/main at 1234567.")),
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

    OnBase::follow(&mut conn, &run);
    let held = keep::Keep::on(&conn)
        .note_get("ticket-base-held", "PRJ-9")
        .unwrap();
    state(&conn, "idle");
    OnBase::follow(&mut conn, &run);
    OnBase::follow(&mut conn, &run);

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
fn reset_hard_to_failure_names_reset_and_folder() {
    use prw_core::git::{Failed, MockGit};
    use prw_store::store;

    let root = std::env::temp_dir().join(format!("prw-onbase-reset-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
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

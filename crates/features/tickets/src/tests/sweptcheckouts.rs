use prw_core::filelock::FileLock;

use super::*;
use crate::ticket::Ticket;

const DAY: i64 = 86_400;
const ENDED: &str = "PRJ-1: its checkout in orders is removed, its PRs ended";
const FORGOTTEN: &str = "PRJ-1: its checkout in orders is removed, nothing is kept of the ticket and the folder is older than 7 days";

fn made_at(folder: &Path) -> i64 {
    clock::secs(std::fs::metadata(folder).unwrap().modified().unwrap())
}

fn another_folder(dir: &StateDir, name: &str) -> PathBuf {
    let folder = dir.checkouts().join("tickets").join(name);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(".git"), "gitdir: elsewhere").unwrap();
    folder
}

fn keep_step(conn: &Db, key: &str, state: &str) {
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why) VALUES (?1, ?2, ?3, 1, 1, 'check', '')
             ON CONFLICT (tbl, key) DO UPDATE SET state = excluded.state",
            prw_store::store::params![TABLE, key, state],
        )
    })
    .unwrap();
}

fn no_pr(conn: &Db) {
    conn.write(|tx| tx.exec("DELETE FROM pictures", []))
        .unwrap();
}

fn session_in(conn: &Db, folder: &Path) {
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began, pass)
             VALUES ('b1', 'build', 'PRJ-9', '', '', 'b1', '', 1, 'working', ?1, 1, '')",
            prw_store::store::params![folder.display().to_string()],
        )
    })
    .unwrap();
}

fn stays(why: &str, folder: &Path) -> String {
    format!(
        "PRJ-1: its checkout in orders stays, {why}: {}",
        folder.display()
    )
}

#[test]
fn a_done_ticket_that_left_my_tickets_loses_its_checkout() {
    let (root, dir, mut conn, folder) = env("left");

    let lines = cleaned_up(&dir, &mut conn, clean);

    assert_eq!(lines, [ENDED]);
    assert!(!folder.exists());
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_checkout_nothing_is_kept_of_goes_once_it_is_older_than_the_kept_logs() {
    for forgotten in [true, false] {
        let (root, dir, mut conn, folder) = env(&format!("forgotten-{forgotten}"));
        let made = made_at(&folder);
        no_pr(&conn);
        if forgotten {
            Ticket::of(&conn, "PRJ-1").forget(&mut conn).unwrap();
        } else {
            keep_step(&conn, "PRJ-1", "");
        }

        let young = cleaned_up_at(&dir, &mut conn, made + DAY, |_| {});
        assert_eq!(young, Vec::<String>::new());
        assert!(folder.is_dir());

        let old = cleaned_up_at(&dir, &mut conn, made + 8 * DAY, clean);
        assert_eq!(old, [FORGOTTEN]);
        assert!(!folder.exists());
        drop(conn);
        let _ = std::fs::remove_dir_all(root);
    }
}

#[test]
fn a_ticket_at_work_or_with_an_open_pr_in_the_repo_keeps_its_checkout() {
    let kept = [
        ("building", Some(("PRJ-1", "build")), false),
        ("part-building", Some(("PRJ-1@orders", "build")), false),
        ("unknown-step", Some(("PRJ-1", "a_newer_step")), false),
        ("open-pr", Some(("PRJ-1", "done")), true),
        ("open-pr-no-step", None, true),
    ];
    for (name, step, open_pr) in kept {
        let (root, dir, mut conn, folder) = env(name);
        let now = made_at(&folder) + 8 * DAY;
        match step {
            Some((unit, state)) => keep_step(&conn, unit, state),
            None => assert!(Ticket::of(&conn, "PRJ-1").forget(&mut conn).unwrap()),
        }
        if open_pr {
            keep_pr(&conn, "orders#11", "PRJ-1", false);
        }

        let lines = cleaned_up_at(&dir, &mut conn, now, |_| {});

        assert_eq!(lines, Vec::<String>::new(), "{name}");
        assert!(folder.is_dir(), "{name}");
        drop(conn);
        let _ = std::fs::remove_dir_all(root);
    }
}

#[test]
fn an_open_pr_in_another_repo_does_not_keep_the_checkout() {
    let (root, dir, mut conn, folder) = env("other-repo");
    keep_pr(&conn, "payments#4", "PRJ-1", false);

    cleaned_up(&dir, &mut conn, clean);

    assert!(!folder.exists());
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_part_in_a_second_repo_loses_its_own_checkout_and_its_note_names_none() {
    let (root, dir, mut conn, folder) = env("part");
    keep_step(&conn, "PRJ-1", "build");
    let part = another_folder(&dir, "payments-PRJ-2");
    std::fs::write(
        dir.config(),
        json!({"repos": [{"repo": "acme/payments", "name": "payments"}]}).to_string(),
    )
    .unwrap();
    keep_step(&conn, "PRJ-2@payments", "done");
    keep_pr(&conn, "payments#4", "PRJ-2", true);
    Work {
        repo: "payments".into(),
        folder: part.display().to_string(),
        branch: "PRJ-2".into(),
    }
    .keep(&mut conn, "PRJ-2@payments")
    .unwrap();

    let lines = cleaned_up(&dir, &mut conn, clean);

    assert_eq!(
        lines,
        ["PRJ-2: its checkout in payments is removed, its PRs ended"]
    );
    assert!(!part.exists() && folder.is_dir());
    let work = Work::of(&conn, "PRJ-2@payments").unwrap();
    assert_eq!((work.folder.as_str(), work.branch.as_str()), ("", "PRJ-2"));
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_live_session_in_the_checkout_or_under_it_keeps_it() {
    for under in ["", "service"] {
        let (root, dir, mut conn, folder) = env(&format!("live-{under}"));
        session_in(&conn, &folder.join(under));

        let lines = cleaned_up(&dir, &mut conn, |_| {});

        assert_eq!(lines, Vec::<String>::new());
        assert!(folder.is_dir());
        drop(conn);
        let _ = std::fs::remove_dir_all(root);
    }
}

#[test]
fn work_that_would_go_with_the_checkout_keeps_it_and_is_told_once_with_the_folder() {
    type Setup = fn(&mut MockGit);
    let cases: [(&str, Setup, &str); 6] = [
        (
            "no-branch",
            |git| {
                git.expect_files().returning(|_, _| Ok(Vec::new()));
                git.expect_unbranched().returning(|_| Ok(true));
            },
            "it has a commit on no branch",
        ),
        (
            "rebase",
            |git| {
                git.expect_files().returning(|_, _| Ok(Vec::new()));
                git.expect_unbranched().returning(|_| Ok(false));
                git.expect_rebase_open().returning(|_| Ok(true));
            },
            "a rebase in it is not finished",
        ),
        (
            "locked",
            |git| {
                holds_nothing(git);
                git.expect_drop_clean_worktree()
                    .returning(|_, _| Err(Failed::Said("it is locked".into())));
            },
            "git would not remove it (it is locked)",
        ),
        (
            "no-status",
            |git| {
                git.expect_files()
                    .returning(|_, _| Err(Failed::Said("fatal: broken".into())));
            },
            "fatal: broken",
        ),
        (
            "no-log",
            |git| {
                git.expect_files().returning(|_, _| Ok(Vec::new()));
                git.expect_unbranched().returning(|_| Err(Failed::TimedOut));
            },
            "git took too long",
        ),
        (
            "no-rebase-read",
            |git| {
                git.expect_files().returning(|_, _| Ok(Vec::new()));
                git.expect_unbranched().returning(|_| Ok(false));
                git.expect_rebase_open()
                    .returning(|_| Err(Failed::TimedOut));
            },
            "git took too long",
        ),
    ];
    for (name, setup, why) in cases {
        let (root, dir, mut conn, folder) = env(name);

        let first = cleaned_up(&dir, &mut conn, setup);
        let second = cleaned_up(&dir, &mut conn, setup);

        assert_eq!(first, [stays(why, &folder)], "{name}");
        assert_eq!(second, Vec::<String>::new(), "{name}");
        assert!(folder.is_dir(), "{name}");
        assert_eq!(
            Work::of(&conn, "PRJ-1").unwrap().folder,
            folder.display().to_string(),
            "{name}"
        );
        drop(conn);
        let _ = std::fs::remove_dir_all(root);
    }
}

#[test]
fn what_was_told_of_a_checkout_is_forgotten_once_its_folder_is_gone() {
    let (root, dir, mut conn, folder) = env("told");
    let told = |conn: &Db| keep::Keep::on(conn).notes("ticket-stays").unwrap().len();
    cleaned_up(&dir, &mut conn, |git| {
        git.expect_files().returning(|_, _| Err(Failed::TimedOut));
    });
    assert_eq!(told(&conn), 1);

    std::fs::remove_dir_all(&folder).unwrap();
    cleaned_up(&dir, &mut conn, |_| {});

    assert_eq!(told(&conn), 0);
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_start_or_a_session_that_comes_while_git_is_asked_keeps_the_checkout() {
    type Comes = fn(&Db, &Path);
    let cases: [(&str, Comes); 2] = [
        ("start-comes", |conn, _| keep_step(conn, "PRJ-1", "read")),
        ("session-comes", session_in),
    ];
    for (name, comes) in cases {
        let (root, dir, mut conn, folder) = env(name);
        let (db, at) = (dir.db(), folder.clone());

        let lines = Db::read_step_in(
            &mut conn,
            |conn| conn,
            |conn| {
                cleaned_up(&dir, conn, |git| {
                    git.expect_files().returning(|_, _| Ok(Vec::new()));
                    git.expect_unbranched().returning(|_| Ok(false));
                    git.expect_rebase_open().returning(move |_| {
                        comes(&store::open(&db).unwrap(), &at);
                        Ok(false)
                    });
                })
            },
        );

        assert_eq!(lines, Vec::<String>::new(), "{name}");
        assert!(folder.is_dir(), "{name}");
        assert_eq!(
            Work::of(&conn, "PRJ-1").unwrap().folder,
            folder.display().to_string(),
            "{name}"
        );
        drop(conn);
        let _ = std::fs::remove_dir_all(root);
    }
}

#[test]
fn a_session_that_comes_while_git_is_asked_keeps_the_checkout_a_move_left() {
    let (root, dir, mut conn, folder) = left_by_a_move("left-session-comes");
    let (db, at) = (dir.db(), folder.clone());

    let lines = cleaned_up(&dir, &mut conn, |git| {
        git.expect_files().returning(|_, _| Ok(Vec::new()));
        git.expect_unpushed().returning(move |_| {
            session_in(&store::open(&db).unwrap(), &at.join("service"));
            Ok(false)
        });
    });

    assert_eq!(lines, Vec::<String>::new());
    assert!(folder.is_dir() && noted(&conn));
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn no_start_looks_at_a_checkout_while_it_is_removed() {
    let (root, dir, mut conn, folder) = env("removal-alone");
    let lock = dir.checkouts().join(".repos").join("orders.lock");

    let lines = cleaned_up(&dir, &mut conn, |git| {
        holds_nothing(git);
        git.expect_drop_clean_worktree()
            .times(1)
            .returning(move |_, gone| {
                assert!(FileLock::try_take(&lock).unwrap().is_none());
                std::fs::remove_dir_all(gone).unwrap();
                Ok(())
            });
    });

    assert_eq!(lines, [ENDED]);
    assert!(!folder.exists());
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_checkout_a_move_left_goes_also_when_the_steps_cannot_be_read() {
    let (root, dir, mut conn, folder) = left_by_a_move("left-no-steps");
    TestDb::rename_table(&dir.db(), "states", "gone").unwrap();

    let lines = cleaned_up(&dir, &mut conn, |git| {
        holds(git, &folder, &[], false);
        git.expect_drop_clean_worktree()
            .times(1)
            .returning(|_, _| Ok(()));
    });

    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].starts_with("checkouts stay: the steps could not be read: "),
        "{lines:?}"
    );
    assert_eq!(lines[1], "PRJ-1: its checkout in orders is removed");
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn checkouts_stay_with_one_line_when_the_steps_or_the_prs_cannot_be_read() {
    for (table, what) in [("states", "steps"), ("pictures", "pull requests")] {
        let (root, dir, mut conn, folder) = env(&format!("no-{table}"));
        another_folder(&dir, "orders-PRJ-2");
        let now = made_at(&folder) + 8 * DAY;
        TestDb::rename_table(&dir.db(), table, "gone").unwrap();

        let lines = cleaned_up_at(&dir, &mut conn, now, |_| {});

        assert!(folder.is_dir());
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].starts_with(&format!("checkouts stay: the {what} could not be read: ")),
            "{lines:?}"
        );
        drop(conn);
        let _ = std::fs::remove_dir_all(root);
    }
}

#[test]
fn a_damaged_pr_keeps_the_checkouts_of_its_repo_with_one_line_and_no_other() {
    let (root, dir, mut conn, folder) = env("damaged-pr");
    let second = another_folder(&dir, "orders-PRJ-2");
    let elsewhere = another_folder(&dir, "payments-PRJ-2");
    std::fs::write(
        dir.config(),
        json!({"repos": [
            {"repo": "acme/orders", "name": "orders"},
            {"repo": "acme/payments", "name": "payments"},
        ]})
        .to_string(),
    )
    .unwrap();
    let now = made_at(&elsewhere) + 8 * DAY;
    keep::Keep::on(&conn)
        .put_picture(PR, "orders#12", 1_000_000, "{")
        .unwrap();

    let lines = cleaned_up_at(&dir, &mut conn, now, clean);

    assert!(folder.is_dir() && second.is_dir());
    assert!(!elsewhere.exists());
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].starts_with("orders: its ticket checkouts stay: ")
            && lines[0].contains("orders#12"),
        "{lines:?}"
    );
    assert!(
        lines[1].starts_with("PRJ-2: its checkout in payments is removed, "),
        "{lines:?}"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_folder_with_no_git_goes_when_it_is_empty_and_stays_when_it_holds_a_file() {
    let (root, dir, mut conn, folder) = env("no-git-file");
    std::fs::remove_file(folder.join(".git")).unwrap();
    std::fs::write(folder.join("notes.txt"), "mine").unwrap();

    let held = cleaned_up(&dir, &mut conn, |_| {});
    assert_eq!(held, Vec::<String>::new());
    assert!(folder.join("notes.txt").is_file());

    std::fs::remove_file(folder.join("notes.txt")).unwrap();
    let empty = cleaned_up(&dir, &mut conn, |_| {});
    assert_eq!(empty, [ENDED]);
    assert!(!folder.exists());
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_checkout_of_a_repo_no_longer_watched_stays() {
    let (root, dir, mut conn, folder) = env("not-watched");
    std::fs::write(dir.config(), json!({"repos": []}).to_string()).unwrap();

    let lines = cleaned_up(&dir, &mut conn, |_| {});

    assert_eq!(lines, Vec::<String>::new());
    assert!(folder.is_dir());
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn one_check_removes_five_checkouts_and_the_next_one_the_rest() {
    let (root, dir, mut conn, folder) = env("many");
    for number in 2..=7 {
        another_folder(&dir, &format!("orders-PRJ-{number}"));
    }
    let now = made_at(&folder) + 9 * DAY;

    let first = cleaned_up_at(&dir, &mut conn, now, clean);
    let second = cleaned_up_at(&dir, &mut conn, now, clean);

    assert_eq!((first.len(), second.len()), (5, 2), "{first:?} {second:?}");
    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

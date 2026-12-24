use std::path::PathBuf;

use mockall::predicate::eq;
use prw_core::programs::MockPrograms;
use prw_core::session::{ClientError, Kind};
use prw_core::sessions::MockSessions;
use prw_store::store;

use super::*;
use crate::runparts::programs_with_claude;
use prw_types::fresh_dir;

#[test]
fn detached_restart_calls_prw_sessions_restart_with_exact_args() {
    let path = fresh_dir("prw-repomove-det");
    let dir = StateDir::new(&path);

    let sessions = MockSessions::new();
    let mut programs = MockPrograms::new();
    programs
        .expect_prw()
        .times(1)
        .with(
            eq(prw_core::session::Tool::TicketWorkflow),
            eq(vec![
                "sessions".to_string(),
                "restart".to_string(),
                "PRJ-1-billing-plan".to_string(),
                "Moved to billing.".to_string(),
            ]),
        )
        .returning(|_, _| Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no prw")));

    let err = Restart::Detached
        .run(
            &dir,
            &sessions,
            &programs,
            &"PRJ-1-billing-plan".parse().unwrap(),
            "Moved to billing.",
        )
        .unwrap_err()
        .to_string();
    assert!(err.contains("the move cannot start: no prw"), "{err}");
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn immediate_restart_closes_and_resumes_the_session_through_its_parts() {
    let path = fresh_dir("prw-repomove-now");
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
    std::fs::write(project.join("claude-move-1.jsonl"), "{}\n").unwrap();
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let sid: prw_types::SessionId = "PRJ-1-billing-plan".parse().unwrap();
    let record = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse("PRJ-1"),
        host: Some(sid.clone()),
        folder: folder.display().to_string(),
        conversation: "claude-move-1".parse().ok(),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &record, false).unwrap();
    drop(conn);

    let mut sessions = MockSessions::new();
    let sid: prw_types::SessionId = "PRJ-1-billing-plan".parse().unwrap();
    sessions
        .expect_end()
        .times(1)
        .with(eq(sid))
        .returning(|_| Ok(()));
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .times(1)
        .withf(|id, _job, _setup, command| {
            id.as_str() == "PRJ-1-billing-plan"
                && command.iter().any(|arg| arg == "--resume")
                && command.iter().any(|arg| arg == "claude-move-1")
                && command.iter().any(|arg| arg == "Moved to billing.")
        })
        .returning(|_, _, _, _| Ok(()));
    let programs = programs_with_claude();
    let skill = dir.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();

    Restart::Now
        .run(
            &dir,
            &sessions,
            &programs,
            &"PRJ-1-billing-plan".parse().unwrap(),
            "Moved to billing.",
        )
        .unwrap();
    let _ = std::fs::remove_dir_all(path);
}

const PART: &str = "PRJ-1-billing-build";

fn ends_once(sessions: &mut MockSessions, id: &str) {
    let sid: prw_types::SessionId = id.parse().unwrap();
    sessions
        .expect_end()
        .times(1)
        .with(eq(sid))
        .returning(|_| Ok(()));
}

fn starts_once(sessions: &mut MockSessions, id: &'static str) {
    sessions
        .expect_start()
        .times(1)
        .withf(move |started, _, _, _| started.as_str() == id)
        .returning(|_, _, _, _| Ok(()));
}

struct Moved {
    path: PathBuf,
    dir: StateDir,
    clone: PathBuf,
    target: PathBuf,
    old: PathBuf,
}

impl Moved {
    fn new(tag: &str) -> Self {
        use serde_json::json;

        let path = std::env::temp_dir().join(format!("prw-repomove-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::env::set_var("HOME", &path);
        std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
        let dir = StateDir::new(&path);
        let clone = dir.checkouts().join(".repos").join("billing");
        std::fs::create_dir_all(clone.join(".git")).unwrap();
        let target = dir.ticket_worktree(&"billing".parse().unwrap(), &"PRJ-1".parse().unwrap());
        std::fs::create_dir_all(&target).unwrap();
        let old = dir.ticket_worktree(&"orders".parse().unwrap(), &"PRJ-1".parse().unwrap());
        let project_name: String = old
            .to_string_lossy()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let project = path.join("claude/projects").join(project_name);
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join("claude-run-1.jsonl"), "{}\n").unwrap();
        let skill = dir.session_skills().join("skills/prw-pr-implement");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
        std::fs::write(
            dir.config(),
            json!({
                "repos": [
                    {"repo": "acme/orders", "name": "orders"},
                    {"repo": "acme/billing", "name": "billing"}
                ]
            })
            .to_string(),
        )
        .unwrap();
        let mut conn = store::open(&dir.db()).unwrap();
        Work {
            repo: "orders".into(),
            folder: old.display().to_string(),
            branch: "feature".into(),
        }
        .keep(&mut conn, "PRJ-1")
        .unwrap();
        let sid: prw_types::SessionId = "PRJ-1-orders-plan".parse().unwrap();
        let record = Record {
            kind: Kind::Plan,
            key: prw_sessions::SessionKey::parse("PRJ-1"),
            host: Some(sid.clone()),
            folder: old.display().to_string(),
            conversation: "claude-run-1".parse().ok(),
            ..Record::new(sid)
        };
        Record::claim(&mut conn, &record, false).unwrap();
        Self {
            path,
            dir,
            clone,
            target,
            old,
        }
    }

    fn part_works_in_the_new_repo(&self, conn: &mut Db) {
        std::fs::create_dir_all(self.target.join(".git")).unwrap();
        let sid: prw_types::SessionId = PART.parse().unwrap();
        let part = Record {
            kind: Kind::Build,
            key: prw_sessions::SessionKey::parse("PRJ-1@billing"),
            host: Some(sid.clone()),
            folder: self.target.display().to_string(),
            ..Record::new(sid)
        };
        Record::claim(conn, &part, false).unwrap();
    }

    fn state_of(conn: &Db, id: &str) -> String {
        Record::get(conn, &id.parse().unwrap())
            .unwrap()
            .unwrap()
            .state
    }

    fn git_with_the_folder_there(&self, fetches: usize) -> prw_core::git::MockGit {
        let mut git = prw_core::git::MockGit::new();
        git.expect_fetch()
            .times(fetches)
            .with(eq(self.clone.clone()), eq(Vec::<String>::new()))
            .returning(|_, _| Ok(()));
        git
    }

    fn git(&self, times: usize) -> prw_core::git::MockGit {
        let mut git = self.git_with_the_folder_there(times);
        git.expect_default_branch().returning(|_| "main".into());
        git.expect_prune_worktrees().return_const(());
        git.expect_add_worktree()
            .times(times)
            .with(
                eq(self.clone.clone()),
                eq(self.target.clone()),
                eq("origin/main"),
            )
            .returning(|_, _, _| Ok(()));
        git
    }

    fn left(conn: &Db) -> Vec<(String, String)> {
        prw_store::keep::Keep::on(conn)
            .notes("ticket-left")
            .unwrap()
    }

    fn note(repo: &str, folder: &std::path::Path) -> (String, String) {
        (format!("PRJ-1/{repo}"), folder.display().to_string())
    }

    fn note_left(conn: &Db, repo: &str, folder: &std::path::Path) {
        let (name, folder) = Self::note(repo, folder);
        prw_store::keep::Keep::on(conn)
            .note_put("ticket-left", &name, &folder)
            .unwrap();
    }

    fn half_removed(&self, conn: &Db) {
        std::fs::write(self.target.join(".git"), "gitdir: gone\n").unwrap();
        std::fs::write(self.target.join("rest.txt"), "rest").unwrap();
        let (name, folder) = Self::note("billing", &self.target);
        prw_store::keep::Keep::on(conn)
            .note_put("ticket-left", &name, &format!("removing\t{folder}"))
            .unwrap();
    }

    fn half_gone(&self, git: &mut prw_core::git::MockGit, changed: &'static [&'static str]) {
        use prw_core::git::Files;

        let at = self.target.clone();
        git.expect_worktrees()
            .returning(move |_| Ok(vec![(at.clone(), None)]));
        git.expect_files().returning(move |_, which| {
            let named = match which {
                Files::Deleted => &["a.txt"][..],
                Files::Changed => changed,
                Files::Unmerged
                | Files::Unsaved
                | Files::Staged
                | Files::Replayed
                | Files::Tracked => &[][..],
            };
            Ok(named.iter().map(ToString::to_string).collect())
        });
        git.expect_unpushed().returning(|_| Ok(false));
    }

    fn started() -> MockSessions {
        let mut sessions = Self::sessions();
        sessions.expect_end().returning(|_| Ok(()));
        sessions.expect_start().returning(|_, _, _, _| Ok(()));
        sessions
    }

    fn sessions() -> MockSessions {
        let mut sessions = MockSessions::new();
        sessions
            .expect_info()
            .returning(|id| Err(ClientError::NotRunning(id.to_string())));
        sessions
    }

    fn run(
        &self,
        conn: &mut Db,
        git: &prw_core::git::MockGit,
        sessions: &MockSessions,
        programs: &MockPrograms,
        how: &Restart,
    ) -> Result<String, Error> {
        self.run_in(&Direct::on(conn), git, sessions, programs, how)
    }

    fn run_in(
        &self,
        lane: &impl Lane,
        git: &prw_core::git::MockGit,
        sessions: &MockSessions,
        programs: &MockPrograms,
        how: &Restart,
    ) -> Result<String, Error> {
        let branches = prw_core::githost::MockGitHost::new();
        RepoMove {
            state_dir: &self.dir,
            sessions,
            programs,
            jira: None,
            git: Some(git),
            branches: Some(&branches),
        }
        .run_in(lane, "PRJ-1", "billing", how)
    }

    fn is_put_back(&self, conn: &Db) {
        let work = Work::of(conn, "PRJ-1").unwrap();
        assert_eq!(work.repo, "orders");
        assert_eq!(work.folder, self.old.display().to_string());
        assert_eq!(work.branch, "feature");
        let kept = Record::get(conn, &"PRJ-1-orders-plan".parse().unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(kept.folder, self.old.display().to_string());
        assert!(Record::get(conn, &"PRJ-1-billing-plan".parse().unwrap())
            .unwrap()
            .is_none());
    }
}

#[test]
fn repomove_run_checks_out_the_new_repo_renames_the_session_and_restarts() {
    let moved = Moved::new("run");
    let mut conn = store::open(&moved.dir.db()).unwrap();
    let git = moved.git(1);
    let mut sessions = Moved::sessions();
    sessions.expect_end().times(1).returning(|_| Ok(()));
    let target = moved.target.clone();
    sessions
        .expect_start()
        .times(1)
        .withf(move |id, _job, setup, command| {
            id.as_str() == "PRJ-1-billing-plan"
                && setup.dir.as_deref() == Some(target.as_path())
                && command
                    .windows(2)
                    .any(|pair| pair[0] == "--resume" && pair[1] == "claude-run-1")
                && command
                    .iter()
                    .any(|arg| arg.contains("PRJ-1") && arg.contains("Moved to billing"))
        })
        .returning(|_, _, _, _| Ok(()));

    let line = moved
        .run(
            &mut conn,
            &git,
            &sessions,
            &programs_with_claude(),
            &Restart::Now,
        )
        .unwrap();

    assert_eq!(line, "Moved to billing: its session starts there.");
    assert_eq!(Work::of(&conn, "PRJ-1").unwrap().repo, "billing");
    assert_eq!(
        Work::of(&conn, "PRJ-1").unwrap().folder,
        moved.target.display().to_string()
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(&moved.path);
}

#[test]
fn a_move_whose_session_cannot_start_puts_the_ticket_back_and_can_be_asked_again() {
    let moved = Moved::new("startfails");
    let mut conn = store::open(&moved.dir.db()).unwrap();
    let git = moved.git(2);
    let mut sessions = Moved::sessions();
    sessions.expect_end().times(2).returning(|_| Ok(()));
    let mut calls = 0;
    sessions
        .expect_start()
        .times(2)
        .returning(move |_, _, _, _| {
            calls += 1;
            if calls == 1 {
                Err(prw_core::session::StartError::NoCommand)
            } else {
                Ok(())
            }
        });
    let programs = programs_with_claude();

    let first = moved.run(&mut conn, &git, &sessions, &programs, &Restart::Now);

    assert!(first.is_err());
    moved.is_put_back(&conn);
    let again = moved.run(&mut conn, &git, &sessions, &programs, &Restart::Now);
    assert_eq!(
        again.unwrap(),
        "Moved to billing: its session starts there."
    );
    assert_eq!(Work::of(&conn, "PRJ-1").unwrap().repo, "billing");
    drop(conn);
    let _ = std::fs::remove_dir_all(&moved.path);
}

#[test]
fn a_move_whose_restart_cannot_be_spawned_puts_the_ticket_back() {
    let moved = Moved::new("spawnfails");
    let mut conn = store::open(&moved.dir.db()).unwrap();
    let git = moved.git(1);
    let sessions = Moved::sessions();
    let mut programs = programs_with_claude();
    programs
        .expect_prw()
        .times(1)
        .returning(|_, _| Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no prw")));

    let first = moved.run(&mut conn, &git, &sessions, &programs, &Restart::Detached);

    assert!(first.unwrap_err().to_string().contains("no prw"));
    moved.is_put_back(&conn);
    drop(conn);
    let _ = std::fs::remove_dir_all(&moved.path);
}

#[test]
fn a_move_notes_the_checkout_it_leaves_and_takes_up_the_one_it_goes_to() {
    let moved = Moved::new("noted");
    let mut conn = store::open(&moved.dir.db()).unwrap();
    Moved::note_left(&conn, "billing", &moved.target);

    moved
        .run(
            &mut conn,
            &moved.git(1),
            &Moved::started(),
            &programs_with_claude(),
            &Restart::Now,
        )
        .unwrap();

    assert_eq!(Moved::left(&conn), [Moved::note("orders", &moved.old)]);
    drop(conn);
    let _ = std::fs::remove_dir_all(&moved.path);
}

#[test]
fn a_move_from_a_folder_that_is_not_the_tickets_checkout_notes_nothing() {
    for (tag, folder) in [("nofolder", ""), ("ownfolder", "/tmp/claude-1000/orders")] {
        let moved = Moved::new(tag);
        let mut conn = store::open(&moved.dir.db()).unwrap();
        Work {
            repo: "orders".into(),
            folder: folder.into(),
            branch: String::new(),
        }
        .keep(&mut conn, "PRJ-1")
        .unwrap();

        moved
            .run(
                &mut conn,
                &moved.git(1),
                &Moved::started(),
                &programs_with_claude(),
                &Restart::Now,
            )
            .unwrap();

        assert_eq!(Moved::left(&conn), [], "{tag}");
        drop(conn);
        let _ = std::fs::remove_dir_all(&moved.path);
    }
}

#[test]
fn a_move_that_does_not_start_leaves_the_notes_as_they_were() {
    for (tag, noted) in [("nonote", false), ("backnote", true)] {
        let moved = Moved::new(tag);
        let mut conn = store::open(&moved.dir.db()).unwrap();
        if noted {
            Moved::note_left(&conn, "billing", &moved.target);
        }
        let before = Moved::left(&conn);
        let mut programs = programs_with_claude();
        programs
            .expect_prw()
            .times(1)
            .returning(|_, _| Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no prw")));

        let failed = moved.run(
            &mut conn,
            &moved.git(1),
            &Moved::sessions(),
            &programs,
            &Restart::Detached,
        );

        assert!(failed.is_err());
        moved.is_put_back(&conn);
        assert_eq!(Moved::left(&conn), before, "{tag}");
        drop(conn);
        let _ = std::fs::remove_dir_all(&moved.path);
    }
}

#[test]
fn a_move_to_the_repo_of_the_tickets_part_ends_the_part_and_starts_the_ticket_there() {
    let moved = Moved::new("part");
    let mut conn = store::open(&moved.dir.db()).unwrap();
    moved.part_works_in_the_new_repo(&mut conn);
    let mut sessions = Moved::sessions();
    ends_once(&mut sessions, PART);
    ends_once(&mut sessions, "PRJ-1-orders-plan");
    starts_once(&mut sessions, "PRJ-1-billing-plan");

    let line = moved
        .run(
            &mut conn,
            &moved.git_with_the_folder_there(1),
            &sessions,
            &programs_with_claude(),
            &Restart::Now,
        )
        .unwrap();

    assert_eq!(line, "Moved to billing: its session starts there.");
    assert_eq!(Work::of(&conn, "PRJ-1").unwrap().repo, "billing");
    assert_eq!(Moved::state_of(&conn, PART), "ended");
    assert_ne!(Moved::state_of(&conn, "PRJ-1-billing-plan"), "ended");
    drop(conn);
    let _ = std::fs::remove_dir_all(&moved.path);
}

#[test]
fn a_build_session_moves_to_the_repo_of_its_part_beside_the_parts_kept_name() {
    let moved = Moved::new("partbuild");
    let mut conn = store::open(&moved.dir.db()).unwrap();
    Record::relabel(
        &mut conn,
        &"PRJ-1-orders-plan".parse().unwrap(),
        Kind::Build,
    )
    .unwrap();
    moved.part_works_in_the_new_repo(&mut conn);
    let mut sessions = Moved::sessions();
    ends_once(&mut sessions, PART);
    ends_once(&mut sessions, "PRJ-1-orders-plan");
    starts_once(&mut sessions, "PRJ-1-billing-build-2");

    moved
        .run(
            &mut conn,
            &moved.git_with_the_folder_there(1),
            &sessions,
            &programs_with_claude(),
            &Restart::Now,
        )
        .unwrap();

    assert_eq!(Moved::state_of(&conn, PART), "ended");
    drop(conn);
    let _ = std::fs::remove_dir_all(&moved.path);
}

#[test]
fn a_move_by_the_sessions_own_word_ends_the_part_before_the_restart_is_asked() {
    let moved = Moved::new("partword");
    let mut conn = store::open(&moved.dir.db()).unwrap();
    moved.part_works_in_the_new_repo(&mut conn);
    let mut sessions = Moved::sessions();
    ends_once(&mut sessions, PART);
    let mut programs = programs_with_claude();
    let db = moved.dir.db();
    programs
        .expect_prw()
        .times(1)
        .withf(move |_, args| {
            args[1] == "restart"
                && args[2] == "PRJ-1-billing-plan"
                && Moved::state_of(&store::open(&db).unwrap(), PART) == "ended"
        })
        .returning(|_, _| Err(std::io::Error::other("not here")));

    let asked = moved.run(
        &mut conn,
        &moved.git_with_the_folder_there(1),
        &sessions,
        &programs,
        &Restart::Detached,
    );

    assert!(asked.unwrap_err().to_string().contains("not here"));
    drop(conn);
    let _ = std::fs::remove_dir_all(&moved.path);
}

#[test]
fn a_move_leaves_the_tickets_part_in_a_third_repo_and_another_tickets_part_alone() {
    let moved = Moved::new("partelsewhere");
    let mut conn = store::open(&moved.dir.db()).unwrap();
    for (id, key) in [
        ("PRJ-1-web-build", "PRJ-1@web"),
        ("PRJ-2-billing-build", "PRJ-2@billing"),
    ] {
        let sid: prw_types::SessionId = id.parse().unwrap();
        let part = Record {
            kind: Kind::Build,
            key: prw_sessions::SessionKey::parse(key),
            host: Some(sid.clone()),
            folder: moved.path.join(id).display().to_string(),
            ..Record::new(sid)
        };
        Record::claim(&mut conn, &part, false).unwrap();
    }
    let mut sessions = Moved::sessions();
    ends_once(&mut sessions, "PRJ-1-orders-plan");
    starts_once(&mut sessions, "PRJ-1-billing-plan");

    moved
        .run(
            &mut conn,
            &moved.git(1),
            &sessions,
            &programs_with_claude(),
            &Restart::Now,
        )
        .unwrap();

    assert_ne!(Moved::state_of(&conn, "PRJ-1-web-build"), "ended");
    assert_ne!(Moved::state_of(&conn, "PRJ-2-billing-build"), "ended");
    drop(conn);
    let _ = std::fs::remove_dir_all(&moved.path);
}

#[test]
fn a_move_whose_part_cannot_be_read_is_put_back_and_ends_no_session() {
    let moved = Moved::new("partunread");
    let mut conn = store::open(&moved.dir.db()).unwrap();
    crate::runparts::keep_unread_session(&conn, PART, "PRJ-1@billing");

    let refused = moved.run(
        &mut conn,
        &moved.git(1),
        &Moved::sessions(),
        &programs_with_claude(),
        &Restart::Now,
    );

    assert!(refused.is_err());
    moved.is_put_back(&conn);
    drop(conn);
    let _ = std::fs::remove_dir_all(&moved.path);
}

#[test]
fn a_move_that_cannot_start_leaves_its_ended_part_to_start_again_at_the_next_check() {
    let moved = Moved::new("partback");
    let mut conn = store::open(&moved.dir.db()).unwrap();
    moved.part_works_in_the_new_repo(&mut conn);
    let mut sessions = Moved::sessions();
    ends_once(&mut sessions, PART);
    ends_once(&mut sessions, "PRJ-1-orders-plan");
    sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Err(prw_core::session::StartError::NoCommand));

    let refused = moved.run(
        &mut conn,
        &moved.git_with_the_folder_there(1),
        &sessions,
        &programs_with_claude(),
        &Restart::Now,
    );

    assert!(refused.is_err());
    moved.is_put_back(&conn);
    let kept: serde_json::Value = serde_json::from_str(
        &prw_store::keep::Keep::on(&conn)
            .note_get("ticket-part", "PRJ-1@billing")
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(kept["ended"], "the ticket's session works in billing now");
    assert_eq!(kept["stuck"], false);
    drop(conn);
    let _ = std::fs::remove_dir_all(&moved.path);
}

#[test]
fn a_move_back_to_a_half_removed_checkout_starts_in_a_new_one() {
    for (tag, starts) in [("half", true), ("halfback", false)] {
        let moved = Moved::new(tag);
        let mut conn = store::open(&moved.dir.db()).unwrap();
        moved.half_removed(&conn);
        let mut git = moved.git(1);
        moved.half_gone(&mut git, &["a.txt"]);
        git.expect_remove_worktree()
            .times(1)
            .with(eq(moved.clone.clone()), eq(moved.target.clone()))
            .returning(|_, gone| {
                std::fs::remove_dir_all(gone).unwrap();
                Ok(())
            });
        let mut sessions = Moved::sessions();
        sessions.expect_end().returning(|_| Ok(()));
        sessions.expect_start().returning(move |_, _, _, _| {
            if starts {
                Ok(())
            } else {
                Err(prw_core::session::StartError::NoCommand)
            }
        });

        let done = moved.run(
            &mut conn,
            &git,
            &sessions,
            &programs_with_claude(),
            &Restart::Now,
        );

        assert_eq!(done.is_ok(), starts, "{tag}");
        let left = if starts {
            Moved::note("orders", &moved.old)
        } else {
            Moved::note("billing", &moved.target)
        };
        assert_eq!(Moved::left(&conn), [left], "{tag}");
        drop(conn);
        let _ = std::fs::remove_dir_all(&moved.path);
    }
}

#[test]
fn a_move_back_to_a_half_removed_checkout_with_a_change_of_a_person_is_refused() {
    let moved = Moved::new("halfown");
    let mut conn = store::open(&moved.dir.db()).unwrap();
    moved.half_removed(&conn);
    let before = Moved::left(&conn);
    let mut git = moved.git(0);
    moved.half_gone(&mut git, &["a.txt", "rest.txt"]);

    let refused = moved.run(
        &mut conn,
        &git,
        &Moved::sessions(),
        &programs_with_claude(),
        &Restart::Now,
    );

    assert_eq!(
        refused.unwrap_err().to_string(),
        format!(
            "{} was being removed and is not whole, but it has a change: save what you need from it, then delete that folder",
            moved.target.display()
        )
    );
    assert!(moved.target.join("rest.txt").exists());
    moved.is_put_back(&conn);
    assert_eq!(Moved::left(&conn), before);
    drop(conn);
    let _ = std::fs::remove_dir_all(&moved.path);
}

struct Watched<'a> {
    lane: Direct<'a>,
    lock: PathBuf,
}

impl Lane for Watched<'_> {
    fn read<T>(&self, job: impl FnOnce(&Db) -> T) -> Result<T, prw_sessions::Error> {
        self.lane.read(job)
    }

    fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, prw_sessions::Error> {
        let taken = prw_core::filelock::FileLock::try_take(&self.lock).unwrap();
        assert!(taken.is_none(), "the repo is free before the move is kept");
        self.lane.write(job)
    }
}

#[test]
fn a_move_holds_the_repo_until_the_ticket_is_written_to_its_new_folder() {
    let moved = Moved::new("alone");
    let mut conn = store::open(&moved.dir.db()).unwrap();
    let lane = Watched {
        lane: Direct::on(&mut conn),
        lock: moved.dir.checkouts().join(".repos/billing.lock"),
    };

    moved
        .run_in(
            &lane,
            &moved.git(1),
            &Moved::started(),
            &programs_with_claude(),
            &Restart::Now,
        )
        .unwrap();

    assert_eq!(Work::of(&conn, "PRJ-1").unwrap().repo, "billing");
    drop(conn);
    let _ = std::fs::remove_dir_all(&moved.path);
}

fn make_agy_session(moved: &Moved, conn: &mut Db, conv: &str) {
    let sid: prw_types::SessionId = "PRJ-1-orders-plan".parse().unwrap();
    conn.write(|tx| {
        tx.exec("DELETE FROM sessions WHERE id = ?1", [&sid])?;
        Ok::<(), prw_store::store::SqlError>(())
    })
    .unwrap();
    let record = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse("PRJ-1"),
        host: Some(sid.clone()),
        folder: moved.old.display().to_string(),
        conversation: conv.parse().ok(),
        cli: prw_core::cli::Cli::Agy,
        first: "Investigate PRJ-1 in orders".into(),
        ..Record::new(sid)
    };
    Record::claim(conn, &record, false).unwrap();
    let logs = moved
        .path
        .join(".gemini/antigravity-cli/brain")
        .join(conv)
        .join(".system_generated/logs");
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::write(
        logs.join("transcript_full.jsonl"),
        concat!(
            r#"{"type":"USER_INPUT","content":"Investigate PRJ-1 in orders"}"#,
            "\n",
            r#"{"type":"PLANNER_RESPONSE","content":"Found the root cause in billing"}"#,
            "\n",
        ),
    )
    .unwrap();
}

#[test]
fn agy_move_now_starts_fresh_conversation_in_new_folder_with_handover() {
    let moved = Moved::new("agy-now");
    let mut conn = store::open(&moved.dir.db()).unwrap();
    make_agy_session(&moved, &mut conn, "agy-conv-1");
    let git = moved.git(1);
    let mut sessions = Moved::sessions();
    sessions.expect_end().times(1).returning(|_| Ok(()));
    let target = moved.target.clone();
    sessions
        .expect_start()
        .times(1)
        .withf(move |id, _job, setup, command| {
            id.as_str() == "PRJ-1-billing-plan"
                && setup.dir.as_deref() == Some(target.as_path())
                && !command.iter().any(|arg| arg == "--conversation")
                && !command.iter().any(|arg| arg == "agy-conv-1")
        })
        .returning(|_, _, _, _| Ok(()));

    let line = moved
        .run(
            &mut conn,
            &git,
            &sessions,
            &crate::runparts::programs_with("agy"),
            &Restart::Now,
        )
        .unwrap();

    assert_eq!(line, "Moved to billing: its session starts there.");
    let kept = Record::get(&conn, &"PRJ-1-billing-plan".parse().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(kept.conversation, None);
    assert!(
        kept.first.contains("Found the root cause in billing"),
        "{}",
        kept.first
    );
    assert!(kept.first.contains("PRJ-1"), "{}", kept.first);
    assert!(
        kept.first.contains(&moved.target.display().to_string()),
        "{}",
        kept.first
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(&moved.path);
}

#[test]
fn agy_move_detached_passes_handover_clears_conversation_and_rolls_back_on_error() {
    let moved = Moved::new("agy-detached");
    let mut conn = store::open(&moved.dir.db()).unwrap();
    make_agy_session(&moved, &mut conn, "agy-conv-2");
    let git = moved.git(1);
    let sessions = Moved::sessions();
    let db = moved.dir.db();
    let target_str = moved.target.display().to_string();
    let mut programs = crate::runparts::programs_with("agy");
    programs
        .expect_prw()
        .times(1)
        .withf(move |tool, args| {
            let cleared = Record::get(
                &store::open(&db).unwrap(),
                &"PRJ-1-billing-plan".parse().unwrap(),
            )
            .unwrap()
            .unwrap()
            .conversation
            .is_none();
            *tool == prw_core::session::Tool::TicketWorkflow
                && args.len() == 4
                && args[0] == "sessions"
                && args[1] == "restart"
                && args[2] == "PRJ-1-billing-plan"
                && args[3].contains("Found the root cause in billing")
                && args[3].contains("PRJ-1")
                && args[3].contains(&target_str)
                && cleared
        })
        .returning(|_, _| Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no prw")));

    let err = moved.run(&mut conn, &git, &sessions, &programs, &Restart::Detached);

    assert!(err.unwrap_err().to_string().contains("no prw"));
    moved.is_put_back(&conn);
    let restored = Record::get(&conn, &"PRJ-1-orders-plan".parse().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(
        restored
            .conversation
            .as_ref()
            .map(prw_types::conversationid::ConversationId::as_str),
        Some("agy-conv-2")
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(&moved.path);
}

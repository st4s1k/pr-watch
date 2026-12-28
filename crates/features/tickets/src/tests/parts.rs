use prw_types::statedir::StateDir;
use std::path::PathBuf;

use mockall::predicate::{eq, function};
use prw_core::programs::MockPrograms;
use prw_core::session::{ClientError, Kind};
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_store::door::Call;
use prw_store::registry::Registry;
use prw_store::store;
use prw_store::testhelp::TestDb;

use prw_sessions::planhold::PlanHold;
use prw_sessions::record::Record;

use super::*;
use crate::flow::TABLE;
use crate::rules::auto::RETRY_WAIT;
use crate::runparts::{programs_with_claude, RunParts};
use prw_types::fresh_dir;

fn setup(name: &str, events: &[&str]) -> (PathBuf, StateDir, Db, Registry) {
    let path = fresh_dir(&format!("prw-parts-{name}"));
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
    let mut parts = RunParts::new();
    setup_sessions(&mut parts.sessions);
    setup_programs(&mut parts.programs);
    let run = crate::ticketrun::TicketRun {
        git,
        branches,
        ..parts.run(dir, None)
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
fn a_part_told_build_it_is_not_told_again_while_its_note_cannot_be_read() {
    let (path, dir, mut conn, _reg) = setup("tell-unread", &["plan", "written", "build_it"]);
    let part = unit("PRJ-1", "billing");
    let (unread, mended) = with_parts(
        &dir,
        None,
        None,
        |sessions| {
            sessions.expect_send().times(1).returning(|_, _| Ok(()));
        },
        |_| {},
        |parts| {
            assert_eq!(parts.tell_parts(&mut conn).len(), 1);
            TestDb::hide_note(&conn, NOTE, &part).unwrap();
            let unread = parts.tell_parts(&mut conn);
            TestDb::show_note(&conn, NOTE, &part).unwrap();
            (unread, parts.tell_parts(&mut conn))
        },
    );

    assert_eq!(unread.len(), 1, "{unread:?}");
    assert!(
        unread[0].starts_with(
            "the notes on tickets' parts cannot be read: PRJ-1's part in billing waits in this check ("
        ),
        "{unread:?}"
    );
    assert!(mended.is_empty(), "its note was kept: {mended:?}");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_part_does_not_end_while_its_note_cannot_be_read() {
    let (path, dir, mut conn, _reg) = setup("end-unread", &["plan", "stop"]);
    let part = unit("PRJ-1", "billing");
    let told = json!({"built": true, "ended": ""}).to_string();
    keep::Keep::on(&conn).note_put(NOTE, &part, &told).unwrap();
    TestDb::hide_note(&conn, NOTE, &part).unwrap();

    let lines = with_parts(
        &dir,
        None,
        None,
        |sessions| {
            sessions.expect_end().times(0);
        },
        |_| {},
        |parts| parts.end_parts(&mut conn),
    );

    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("PRJ-1's part in billing waits"),
        "{lines:?}"
    );
    TestDb::show_note(&conn, NOTE, &part).unwrap();
    assert_eq!(
        keep::Keep::on(&conn).note_get(NOTE, &part).unwrap(),
        Some(told)
    );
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

#[test]
fn begin_parts_checks_out_second_repo_and_starts_its_part_session() {
    let mut two = TwoRepos::new("begin", &["plan", "written"]);
    two.session("PRJ-1-orders-plan", "PRJ-1", prw_types::clock::now());

    let lines = two.check(1, 0);

    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("change in payments"), "{lines:?}");
}

#[test]
fn a_part_started_again_after_a_stop_is_told_build_it_again_once() {
    let mut two = with_a_dead_part("again", BUILDING_NOW);
    two.note(&json!({"built": true, "ended": "its ticket stopped"}));

    let lines = two.check(1, 1);

    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[1], "PRJ-1: Build it: its part in payments was told");
    assert_eq!(two.check(0, 0), [] as [String; 0]);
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
        let path = fresh_dir(&format!("prw-parts-reopen-{case}"));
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
            |programs| *programs = programs_with_claude(),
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

    let path = fresh_dir("prw-parts-order-reopen");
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

struct TwoRepos {
    path: PathBuf,
    dir: StateDir,
    conn: Db,
    reg: Registry,
    now: i64,
}

impl TwoRepos {
    const PART: &'static str = "PRJ-1@payments";

    fn new(name: &str, events: &[&str]) -> Self {
        let (path, dir, mut conn, reg) = setup(name, events);
        std::env::set_var("HOME", &path);
        session_ended(&conn, "PRJ-1-billing-build");
        std::fs::create_dir_all(dir.checkouts().join(".repos/payments/.git")).unwrap();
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
        let skill = dir.session_skills().join("skills/prw-pr-implement");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
        Self {
            path,
            dir,
            conn,
            reg,
            now: prw_types::clock::now(),
        }
    }

    fn session(&mut self, id: &str, key: &str, began: i64) {
        let sid: prw_types::SessionId = id.parse().unwrap();
        let one = Record {
            kind: Kind::Build,
            key: prw_sessions::SessionKey::parse(key),
            host: Some(sid.clone()),
            state: "idle".into(),
            began,
            since: began,
            ..Record::new(sid)
        };
        Record::claim(&mut self.conn, &one, false).unwrap();
        self.conn
            .write(|tx| {
                tx.exec(
                    "UPDATE sessions SET state = 'idle', began = ?2 WHERE id = ?1",
                    store::params![id, began],
                )
            })
            .unwrap();
    }

    fn dies(&self, key: &str) {
        self.conn
            .write(|tx| {
                tx.exec(
                    "UPDATE sessions SET state = 'ended' WHERE key = ?1",
                    store::params![key],
                )
            })
            .unwrap();
    }

    fn note(&self, note: &Value) {
        keep::Keep::on(&self.conn)
            .note_put(NOTE, Self::PART, &note.to_string())
            .unwrap();
    }

    fn goes(&mut self, event: &str) {
        Call {
            tbl: TABLE,
            key: "PRJ-1",
            event,
            by: "session:b",
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut self.conn, &self.reg, 1_000_000)
        .unwrap();
    }

    fn pr(&self, key: &str, merged: bool) {
        let picture = prw_pr::picture::Picture {
            key: key.into(),
            mine: true,
            ticket: "PRJ-1".parse().ok(),
            merged,
            closed: merged,
            ..prw_pr::picture::Picture::default()
        };
        keep::Keep::on(&self.conn)
            .put_picture(
                prw_pr::engine::PR,
                key,
                1_000_000,
                &serde_json::to_string(&picture).unwrap(),
            )
            .unwrap();
    }

    fn check(&mut self, starts: usize, sends: usize) -> Vec<String> {
        self.check_with(true, starts, sends)
    }

    fn check_with(&mut self, checkout_works: bool, starts: usize, sends: usize) -> Vec<String> {
        let mut git = prw_core::git::MockGit::new();
        let clone = self.dir.checkouts().join(".repos/payments");
        let target = self
            .dir
            .ticket_worktree(&"payments".parse().unwrap(), &"PRJ-1".parse().unwrap());
        git.expect_fetch()
            .with(eq(clone.clone()), eq(Vec::<String>::new()))
            .returning(|_, _| Ok(()));
        git.expect_default_branch().returning(|_| "main".into());
        git.expect_prune_worktrees().return_const(());
        git.expect_add_worktree()
            .with(eq(clone), eq(target), eq("origin/main"))
            .returning(|_, _, _| Ok(()));
        let branches = prw_core::githost::MockGitHost::new();
        let data = json!({"rows": [{"key": "PRJ-1"}]});
        let Self { dir, conn, now, .. } = self;
        with_parts(
            dir,
            checkout_works.then_some(&git as &dyn prw_core::git::Git),
            Some(&branches),
            |sessions| {
                sessions.expect_info().returning(|id| {
                    if id.as_str().contains("payments") {
                        Err(ClientError::NotRunning(id.to_string()))
                    } else {
                        Ok(json!({"attached": false}))
                    }
                });
                sessions
                    .expect_start()
                    .times(starts)
                    .withf(|id, _, _, command| {
                        id.as_str().contains("payments")
                            && command.iter().any(|arg| arg.contains("update webhook"))
                    })
                    .returning(|_, _, _, _| Ok(()));
                sessions
                    .expect_send()
                    .times(sends)
                    .withf(|id, text| {
                        id.as_str().contains("payments") && text.contains("Build it:")
                    })
                    .returning(|_, _| Ok(()));
            },
            |programs| *programs = programs_with_claude(),
            |parts| {
                let mut reg = Registry::default();
                crate::step::register(&mut reg);
                parts.follow_on(
                    &reg,
                    conn,
                    &data,
                    &prw_pr::pictureshelf::PictureShelf::new(),
                    *now,
                )
            },
        )
    }

    fn step_after_the_flow(&mut self) -> Option<Step> {
        let data = json!({"rows": [{"key": "PRJ-1", "mine": true, "status": "In Progress"}]});
        let Self { dir, conn, reg, .. } = self;
        with_parts(
            dir,
            None,
            None,
            |_| {},
            |_| {},
            |parts| {
                crate::flow::Flow {
                    run: parts.run,
                    reg,
                    now: 1_000_000,
                }
                .follow(conn, &data)
            },
        );
        Ticket::of(conn, "PRJ-1").step()
    }

    fn usage_ends_at(&self, until: i64) {
        for cli in [prw_core::cli::Cli::Claude, prw_core::cli::Cli::Agy] {
            PlanHold::set(&self.conn, cli, until).unwrap();
        }
    }

    fn lives_again(&self, id: &str) {
        self.conn
            .write(|tx| {
                tx.exec(
                    "UPDATE sessions SET state = 'idle' WHERE id = ?1",
                    store::params![id],
                )
            })
            .unwrap();
    }

    fn errors(&self) -> Vec<prw_errors::Record> {
        prw_errors::Record::list(&self.conn, false).unwrap()
    }
}

impl Drop for TwoRepos {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

const BUILDING_NOW: &[&str] = &["plan", "written", "build_it"];
const AT_PR: &[&str] = &["plan", "written", "build_it", "test", "pr_opened"];

fn with_a_dead_part(name: &str, events: &[&str]) -> TwoRepos {
    let mut two = TwoRepos::new(name, events);
    let now = prw_types::clock::now();
    two.session("PRJ-1-orders-build", "PRJ-1", now - 200);
    two.session("PRJ-1-payments-build", TwoRepos::PART, now - 100);
    two.dies(TwoRepos::PART);
    two.note(&json!({"built": true, "ended": ""}));
    two
}

#[test]
fn a_part_whose_session_died_is_started_again_and_told_build_it_once() {
    let mut two = with_a_dead_part("died", BUILDING_NOW);

    let lines = two.check(1, 1);

    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].contains("change in payments"), "{lines:?}");
    assert_eq!(lines[1], "PRJ-1: Build it: its part in payments was told");
    assert_eq!(two.check(0, 0), [] as [String; 0]);
    assert!(two.errors().is_empty());
}

#[test]
fn a_part_that_dies_twice_in_one_run_of_its_ticket_is_reported_once_and_stays_down() {
    let mut two = with_a_dead_part("twice", BUILDING_NOW);
    two.check(1, 1);
    two.dies(TwoRepos::PART);

    for _ in 0..3 {
        two.check(0, 0);
        let errors = two.errors();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].source, "session-ended:PRJ-1@payments");
        assert_eq!(
            errors[0].message,
            "PRJ-1: its session in payments ended a second time"
        );
        assert_eq!(
            errors[0].detail.as_deref(),
            Some("PR Watch started it again once. Its change in payments has no PR.")
        );
        assert_eq!(errors[0].count, 1, "told once");
    }
}

#[test]
fn a_part_that_died_twice_starts_again_with_the_next_run_of_its_ticket() {
    let mut two = with_a_dead_part("next-run", BUILDING_NOW);
    two.check(1, 1);
    two.dies(TwoRepos::PART);
    two.check(0, 0);
    assert_eq!(two.errors().len(), 1);
    two.dies("PRJ-1");
    two.session("PRJ-1-orders-build-2", "PRJ-1", prw_types::clock::now());

    two.check(1, 1);

    assert!(two.errors().is_empty(), "its start settles the error");
}

#[test]
fn a_part_missing_once_the_first_pr_is_open_is_started_with_no_session_of_its_ticket() {
    let mut two = with_a_dead_part("at-pr", AT_PR);
    two.pr("orders#167", false);
    two.dies("PRJ-1");

    let lines = two.check(1, 1);

    assert!(lines[0].contains("change in payments"), "{lines:?}");
}

#[test]
fn a_part_with_a_pr_in_this_round_is_never_started_again() {
    for (name, merged) in [("pr-open", false), ("pr-merged", true)] {
        let mut two = with_a_dead_part(name, AT_PR);
        two.pr("payments#31", merged);

        assert_eq!(two.check(0, 0), [] as [String; 0], "{name}");
        assert!(two.errors().is_empty(), "{name}");
    }
}

#[test]
fn a_part_whose_folder_cannot_be_made_is_tried_every_ten_minutes_and_reported_once_at_pr() {
    let mut two = TwoRepos::new("no-folder", BUILDING_NOW);
    two.session("PRJ-1-orders-build", "PRJ-1", prw_types::clock::now());
    assert_eq!(two.check_with(false, 0, 0).len(), 1);
    assert!(
        two.errors().is_empty(),
        "nothing to say before the first PR"
    );
    two.goes("test");
    two.goes("pr_opened");

    for _ in 0..2 {
        assert_eq!(two.check_with(false, 0, 0), [] as [String; 0], "it waits");
        two.now += RETRY_WAIT;
        let lines = two.check_with(false, 0, 0);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("did not start"), "{lines:?}");
        let errors = two.errors();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].count, 1, "told once");
        assert_eq!(
            errors[0].message,
            "PRJ-1: its session in payments did not start"
        );
    }

    two.now += RETRY_WAIT;
    two.check(1, 1);
    assert!(two.errors().is_empty(), "its start settles the error");
    two.dies(TwoRepos::PART);
    two.check(1, 1);
}

#[test]
fn a_part_held_by_the_usage_limit_keeps_its_merged_ticket_at_pr_and_starts_once_the_hold_is_over() {
    let mut two = with_a_dead_part("held", AT_PR);
    two.pr("orders#167", true);
    two.usage_ends_at(prw_types::clock::now() + 3600);

    let lines = two.check(0, 0);

    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("reached its usage limit"), "{lines:?}");
    assert!(two.errors().is_empty(), "{:?}", two.errors());
    assert_eq!(two.step_after_the_flow(), Some(Step::Pr));

    two.usage_ends_at(prw_types::clock::now() - 1);
    two.now += RETRY_WAIT;
    two.check(1, 1);
    assert_eq!(two.step_after_the_flow(), Some(Step::Pr));
}

#[test]
fn a_given_up_part_that_lives_again_holds_its_ticket_and_settles_its_error() {
    let mut two = with_a_dead_part("lives-again", AT_PR);
    two.check(1, 1);
    two.dies(TwoRepos::PART);
    two.check(0, 0);
    assert_eq!(two.errors().len(), 1);
    two.pr("orders#167", true);
    two.lives_again("PRJ-1-payments-build");

    assert_eq!(two.step_after_the_flow(), Some(Step::Pr));
    two.check(0, 0);
    assert!(two.errors().is_empty(), "it lives: nothing is wrong");
    two.dies(TwoRepos::PART);
    assert_eq!(two.step_after_the_flow(), Some(Step::Pr));
}

#[test]
fn a_part_that_died_twice_stays_down_while_its_tickets_session_cannot_be_read() {
    let mut two = with_a_dead_part("damaged", AT_PR);
    two.pr("orders#167", false);
    two.check(1, 1);
    two.dies(TwoRepos::PART);
    two.dies("PRJ-1");
    crate::runparts::damage_session(&two.conn, "PRJ-1-orders-build");

    let lines = two.check(0, 0);

    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with(
            "PRJ-1: its part in payments did not start: its sessions could not be read: "
        ),
        "{lines:?}"
    );
    crate::runparts::mend_session(&two.conn, "PRJ-1-orders-build");
    two.check(0, 0);
    assert_eq!(two.errors().len(), 1, "it is given up as before");
}

fn assert_all_wait(lines: &[String], unread: &str) {
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with(&format!(
            "the {unread} cannot be read: the parts of your tickets wait in this check ("
        )),
        "{lines:?}"
    );
}

#[test]
fn a_part_whose_session_ended_is_not_started_while_its_note_cannot_be_read() {
    let mut two = with_a_dead_part("note-unread", BUILDING_NOW);
    TestDb::hide_note(&two.conn, NOTE, TwoRepos::PART).unwrap();

    let lines = two.check(0, 0);

    assert_all_wait(&lines, "notes on tickets' parts");
    TestDb::show_note(&two.conn, NOTE, TwoRepos::PART).unwrap();
    assert_eq!(two.check(1, 1).len(), 2, "it starts once its note reads");
}

#[test]
fn a_part_with_an_open_pr_is_not_started_while_the_prs_cannot_be_read() {
    let mut two = with_a_dead_part("prs-unread", AT_PR);
    two.pr("payments#31", false);
    TestDb::rename_table(&two.dir.db(), "pictures", "pictures_gone").unwrap();

    let lines = two.check(0, 0);

    assert_all_wait(&lines, "pull requests");
}

#[test]
fn no_part_is_started_or_told_while_the_live_sessions_cannot_be_read() {
    let mut two = with_a_dead_part("live-unread", BUILDING_NOW);
    crate::runparts::damage_session(&two.conn, "PRJ-1-orders-build");

    let lines = two.check(0, 0);

    assert_all_wait(&lines, "sessions");
}

#[test]
fn secondary_part_gate_hold_keeps_live_main_step_and_resumes_pr_part_by_hand() {
    use prw_core::plan::Plan;
    use prw_core::table::Who;
    use prw_types::clock;

    let mut two = TwoRepos::new("part-gate-live-main", BUILDING_NOW);
    let now = clock::parse("2026-11-02T09:00:00Z").unwrap();
    let reopen = now + 3600;
    two.now = now;
    std::env::set_var("PRW_NOW", clock::stamp(now));
    std::fs::write(
        two.dir.config(),
        json!({
            "repos": [
                {"repo": "acme/orders", "name": "orders"},
                {"repo": "acme/payments", "name": "payments"}
            ],
            "sessions": {"cli": "claude", "usage_fallback": false},
            "usage": {"read": true, "stop_window": 90}
        })
        .to_string(),
    )
    .unwrap();
    two.session("PRJ-1-orders-build", "PRJ-1", now - 200);

    let closed_plan = move || {
        Ok(Plan {
            week: 95.0,
            week_reset: clock::stamp(reopen),
            window: Some(95.0),
            window_reset: Some(clock::stamp(reopen)),
            kind: None,
        })
    };
    let data = json!({"rows": [{"key": "PRJ-1", "mine": true, "title": "Orders task"}]});
    let git = crate::runparts::RunParts::git(|git| {
        git.expect_fetch().returning(|_, _| Ok(()));
        git.expect_default_branch().returning(|_| "main".into());
        git.expect_prune_worktrees().return_const(());
        git.expect_add_worktree().returning(|_, _, _| Ok(()));
    });
    let branches = crate::runparts::branches_named(.., &[]);
    let mut parts_run = crate::runparts::RunParts::with_sessions(|s| {
        s.expect_list().returning(Vec::new);
        s.expect_info().returning(|id| {
            if id.as_str().contains("payments") {
                Err(ClientError::NotRunning(id.to_string()))
            } else {
                Ok(json!({"attached": false}))
            }
        });
    });
    parts_run.programs = programs_with_claude();
    parts_run.claude.expect_plan().returning(closed_plan);
    parts_run.notifier.expect_send().returning(|_, _| ());
    let mut run = parts_run.run(&two.dir, None);
    run.git = Some(&git);
    run.branches = Some(&branches);

    let lines = Parts { run: &run }.follow_on(
        &two.reg,
        &mut two.conn,
        &data,
        &prw_pr::pictureshelf::PictureShelf::new(),
        now,
    );
    assert!(
        lines.iter().any(|line| line.contains("Waiting for gate")),
        "{lines:?}"
    );
    assert_eq!(
        Ticket::of(&two.conn, "PRJ-1").step(),
        Some(Step::Build),
        "live main session stays in Build"
    );
    assert_eq!(
        Ticket::of(&two.conn, "PRJ-1").gate(&two.conn).unwrap(),
        None
    );

    Ticket::of(&two.conn, "PRJ-1")
        .advance(
            &mut two.conn,
            &two.reg,
            crate::event::StepEvent::Test,
            "main session tests",
            Who::Session("PRJ-1-orders-build"),
            now + 10,
        )
        .unwrap();
    Ticket::of(&two.conn, "PRJ-1")
        .advance(
            &mut two.conn,
            &two.reg,
            crate::event::StepEvent::PrOpened,
            "main PR opened",
            Who::Session("PRJ-1-orders-build"),
            now + 20,
        )
        .unwrap();
    two.dies("PRJ-1");
    two.pr("orders#167", false);

    let lines_pr = Parts { run: &run }.follow_on(
        &two.reg,
        &mut two.conn,
        &data,
        &prw_pr::pictureshelf::PictureShelf::new(),
        now + 30,
    );
    assert!(
        lines_pr
            .iter()
            .any(|line| line.contains("Waiting for gate")),
        "{lines_pr:?}"
    );
    assert_eq!(
        Ticket::of(&two.conn, "PRJ-1").step(),
        Some(Step::WaitingForGate)
    );
    let gate = Ticket::of(&two.conn, "PRJ-1")
        .gate(&two.conn)
        .unwrap()
        .expect("ticket-gate kept in Pr");
    assert_eq!(gate.resume_to, "pr");

    let mut manual_parts = crate::runparts::RunParts::with_sessions(|s| {
        s.expect_list().returning(Vec::new);
        s.expect_info()
            .returning(|id| Err(ClientError::NotRunning(id.to_string())));
        s.expect_start()
            .times(1)
            .withf(|id, _, _, _| id.as_str().contains("payments"))
            .returning(|_, _, _, _| Ok(()));
    });
    manual_parts.programs = programs_with_claude();
    manual_parts.claude.expect_plan().returning(closed_plan);
    manual_parts.notifier.expect_send().returning(|_, _| ());
    let mut manual_run = manual_parts.run(&two.dir, None);
    manual_run.git = Some(&git);
    manual_run.branches = Some(&branches);
    let resumed = manual_run
        .start_by(&two.reg, &mut two.conn, "PRJ-1", None, Who::You, now + 40)
        .unwrap();
    assert!(resumed.contains("PRJ-1"), "{resumed}");
    assert_eq!(Ticket::of(&two.conn, "PRJ-1").step(), Some(Step::Pr));
    assert_eq!(
        Ticket::of(&two.conn, "PRJ-1").gate(&two.conn).unwrap(),
        None
    );
    std::env::remove_var("PRW_NOW");
}

use super::*;
use crate::runs::Runs;
use prw_core::session::Kind;
use prw_store::door::Call;
use prw_store::pass::Pass;
use prw_store::registry::Registry;
use prw_store::store;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

static RUN: AtomicU32 = AtomicU32::new(0);

const PR_KEY: &str = "orders#201";
const SESSION_ID: &str = "orders-201-review";
const BEGAN: i64 = 1_000_000;

struct World {
    conn: prw_store::store::Db,
    reg: Registry,
    dir: PathBuf,
}

impl World {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "prw-rv-settle-{}-{}-{}",
            std::process::id(),
            RUN.fetch_add(1, Ordering::SeqCst),
            name
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let state_dir = StateDir::new(&dir);
        let conn = store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        crate::register(&mut reg);
        Self { conn, reg, dir }
    }

    fn setup_running_pass(&mut self, event_at: i64) {
        let state_dir = StateDir::new(&self.dir);
        for (event, by) in [("seen_draft", "check"), ("new_head", "app")] {
            Call {
                tbl: "pr",
                key: PR_KEY,
                event,
                by,
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(&mut self.conn, &self.reg, BEGAN)
            .unwrap();
        }
        let mut ctx = Ctx {
            conn: &mut self.conn,
            state_dir: &state_dir,
            reg: &self.reg,
            now: BEGAN,
            auto_work: prw_store::check::AutoWork {
                fix: true,
                push: true,
            },
            auto_branch: prw_store::check::AutoBranch {
                merge: false,
                rebase: false,
            },
        };
        ReviewPass::of(PR_KEY).queue(&mut ctx).unwrap();
        ReviewPass::of(PR_KEY)
            .advance(&mut ctx, PassEvent::Start, Who::App)
            .unwrap();
        ReviewPass::of(PR_KEY)
            .started(&mut ctx, SESSION_ID, false)
            .unwrap();
        let sid: prw_types::SessionId = SESSION_ID.parse().unwrap();
        let record = Record {
            kind: Kind::Review,
            pr: PR_KEY.into(),
            host: Some(sid.clone()),
            since: BEGAN,
            began: BEGAN,
            state: "starting".into(),
            ..Record::new(sid)
        };
        Record::claim(&mut self.conn, &record, false).unwrap();
        self.conn
            .write(|tx| tx.exec(
                &format!(
                    "UPDATE sessions SET state = 'ended', event_at = {event_at} WHERE id = '{SESSION_ID}'"
                ),
                [],
            ))
            .unwrap();
    }

    fn last_pass_move(&self) -> (String, String) {
        self.conn
            .rx().query_row(
                "SELECT event, \"by\" FROM moves WHERE tbl = 'pass' AND key = ?1 ORDER BY version DESC LIMIT 1",
                [PR_KEY],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_review_pass_whose_session_closed_before_beginning_ends_stopped_not_done() {
    let mut w = World::new("never-began");
    w.setup_running_pass(0);
    let state_dir = StateDir::new(&w.dir);
    let mut ctx = Ctx {
        conn: &mut w.conn,
        state_dir: &state_dir,
        reg: &w.reg,
        now: BEGAN + 601,
        auto_work: prw_store::check::AutoWork {
            fix: true,
            push: true,
        },
        auto_branch: prw_store::check::AutoBranch {
            merge: false,
            rebase: false,
        },
    };
    Act::settle(
        &mut ctx,
        &state_dir,
        &prw_core::sessions::MockSessions::new(),
        &prw_core::programs::MockPrograms::new(),
        &prw_core::cli::provider::MockProvider::new(),
        &prw_core::notifier::MockNotifier::new(),
        None,
    )
    .unwrap();

    assert_eq!(Pass::kept(&w.conn, PR_KEY).unwrap(), Some(Pass::Queued));
    assert_eq!(w.last_pass_move(), ("queue".to_string(), "app".to_string()));
    let runs = Runs::list(&w.conn, PR_KEY).unwrap();
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0]["outcome"], "stopped", "{runs:?}");
    assert_eq!(runs[0]["tone"], "red", "{runs:?}");
}

#[test]
fn a_review_pass_whose_session_ended_after_working_still_ends_done() {
    let mut w = World::new("worked");
    w.setup_running_pass(BEGAN + 30);
    let state_dir = StateDir::new(&w.dir);
    let mut ctx = Ctx {
        conn: &mut w.conn,
        state_dir: &state_dir,
        reg: &w.reg,
        now: BEGAN + 60,
        auto_work: prw_store::check::AutoWork {
            fix: true,
            push: true,
        },
        auto_branch: prw_store::check::AutoBranch {
            merge: false,
            rebase: false,
        },
    };
    Act::settle(
        &mut ctx,
        &state_dir,
        &prw_core::sessions::MockSessions::new(),
        &prw_core::programs::MockPrograms::new(),
        &prw_core::cli::provider::MockProvider::new(),
        &prw_core::notifier::MockNotifier::new(),
        None,
    )
    .unwrap();

    assert_eq!(Pass::kept(&w.conn, PR_KEY).unwrap(), Some(Pass::Ended));
    assert_eq!(
        w.last_pass_move(),
        ("done".to_string(), format!("session:{SESSION_ID}"))
    );
}

#[test]
fn an_immediate_retry_posts_the_stop_comment_and_dismisses_the_old_lock() {
    use crate::sessionworld::{World as ReviewWorld, KEY, NOW};
    use prw_core::cli::provider::MockProvider;
    use prw_core::config::Settings;
    use prw_core::githost::MockGitHost;
    use prw_core::githost::{Facts, ReviewEvent, Wrote};
    use prw_core::notifier::MockNotifier;
    use prw_pr::picture::Picture;
    use prw_store::check::{AutoBranch, AutoWork, Round};
    use std::sync::{Arc, Mutex};

    const ID: &str = "orders-301-review";
    let mut w = ReviewWorld::new("retry-lock-order");
    w.watched();
    let state_dir = w.state_dir();
    Settings::put(&state_dir, &["me"], serde_json::json!("me")).unwrap();
    Settings::put(&state_dir, &["auto_review", "on"], serde_json::json!(true)).unwrap();
    let skill = state_dir.join("skills/prw-pr-review");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-review\n---\n").unwrap();
    let home_skill = w.dir.join(".claude/skills/prw-pr-review");
    std::fs::create_dir_all(&home_skill).unwrap();
    std::fs::write(
        home_skill.join("SKILL.md"),
        "---\nname: prw-pr-review\n---\n",
    )
    .unwrap();
    w.picture(&Picture {
        key: KEY.into(),
        head: Some("0000301".parse().unwrap()),
        author: "ann".into(),
        mine: false,
        ..Picture::default()
    });
    w.running(ID);
    w.live(ID, Kind::Review, "working", NOW);
    Claim::take(
        &mut w.conn,
        KEY,
        &Claim::new(ID, "0000301", "ann", NOW),
        false,
    )
    .unwrap();
    Lock {
        id: "old-lock".into(),
        session: ID.into(),
        head: "0000301".into(),
        step: 3,
        began: NOW,
        at: NOW + 3600,
        ..Lock::default()
    }
    .put(&mut w.conn, KEY)
    .unwrap();

    w.detached_until_ended(ID);
    w.sessions
        .expect_screen()
        .returning(|_| Ok(serde_json::json!({ "text": "" })));
    w.sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));

    let events = Arc::new(Mutex::new(Vec::<&'static str>::new()));
    let mut reads = MockGitHost::new();
    reads.expect_review_off().returning(|_, _, _| false);
    reads.expect_facts().returning(|_, _| {
        Ok(Facts {
            open: true,
            head: "0000301".parse().unwrap(),
            author: "ann".parse().unwrap(),
            base: "main".into(),
            default_branch: "main".into(),
        })
    });

    let mut writes = MockGitHost::new();
    let ev_edit = Arc::clone(&events);
    writes
        .expect_edit_review()
        .withf(|_, _, id, body| {
            id == "old-lock"
                && body.contains("The session stopped answering. It tries once more by itself.")
        })
        .times(1)
        .returning(move |_, _, id, _| {
            ev_edit.lock().unwrap().push("edit_old");
            Wrote::Done(id.to_string())
        });
    let ev_dismiss = Arc::clone(&events);
    writes
        .expect_dismiss()
        .withf(|_, _, id, _| id == "old-lock")
        .times(1)
        .returning(move |_, _, id, _| {
            ev_dismiss.lock().unwrap().push("dismiss_old");
            Wrote::Done(id.to_string())
        });
    let ev_new = Arc::clone(&events);
    writes
        .expect_review()
        .withf(|_, _, event, head, _, _| {
            *event == ReviewEvent::RequestChanges && head.as_str() == "0000301"
        })
        .times(1)
        .returning(move |_, _, _, _, _, _| {
            ev_new.lock().unwrap().push("put_new");
            Wrote::Done("new-lock".into())
        });
    writes
        .expect_fold_old_reviews()
        .times(1)
        .returning(|_, _, _| Ok(()));

    let branches = MockGitHost::new();
    let link = MockProvider::new();
    let notifier = MockNotifier::new();
    let mut found: () = ();
    let mut round = Round {
        state_dir: &state_dir,
        conn: &mut w.conn,
        registry: &w.reg,
        now: NOW + 3600,
        auto_work: AutoWork {
            fix: true,
            push: true,
        },
        auto_branch: AutoBranch {
            merge: false,
            rebase: false,
        },
        repos: &[],
        failed: &[],
        main_shas: Round::no_shas(),
        jira_me: None,
        found: &mut found,
    };
    let parts = RunParts {
        reads: Some(&reads),
        writes: Some(&writes),
        branches: Some(&branches),
        git: None,
        account: None,
        board: None,
        sessions: &w.sessions,
        programs: &w.programs,
        claude: &link,
        notifier: &notifier,
        include_mine: true,
    };
    Act::run(&mut round, &parts);

    assert_eq!(
        *events.lock().unwrap(),
        vec!["edit_old", "dismiss_old", "put_new"]
    );
    let lock = Lock::get(&w.conn, KEY).unwrap().unwrap();
    assert_eq!(lock.id, "new-lock");
}

use super::*;
use crate::runs::Runs;
use prw_core::door::Call;
use prw_core::pass::Pass;
use prw_core::session::Kind;
use prw_core::store;
use prw_core::table::Registry;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

static RUN: AtomicU32 = AtomicU32::new(0);

const PR_KEY: &str = "orders#201";
const SESSION_ID: &str = "orders-201-review";
const BEGAN: i64 = 1_000_000;

struct World {
    conn: prw_core::store::Connection,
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
            auto_work: prw_core::check::AutoWork {
                fix: true,
                push: true,
            },
            auto_branch: prw_core::check::AutoBranch {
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
        let record = Record {
            id: SESSION_ID.into(),
            kind: Kind::Review,
            pr: PR_KEY.into(),
            host: SESSION_ID.into(),
            since: BEGAN,
            began: BEGAN,
            state: "starting".into(),
            ..Record::default()
        };
        Record::claim(&mut self.conn, &record, false).unwrap();
        self.conn
            .execute(
                &format!(
                    "UPDATE sessions SET state = 'ended', event_at = {event_at} WHERE id = '{SESSION_ID}'"
                ),
                [],
            )
            .unwrap();
    }

    fn last_pass_move(&self) -> (String, String) {
        self.conn
            .query_row(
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
        auto_work: prw_core::check::AutoWork {
            fix: true,
            push: true,
        },
        auto_branch: prw_core::check::AutoBranch {
            merge: false,
            rebase: false,
        },
    };
    Act::settle(
        &mut ctx,
        &state_dir,
        &prw_core::sessions::MockSessions::new(),
        &prw_core::programs::MockPrograms::new(),
        &prw_core::claudelink::MockClaudeLink::new(),
        &prw_core::notifier::MockNotifier::new(),
        None,
    )
    .unwrap();

    assert_eq!(Pass::kept(&w.conn, PR_KEY).unwrap(), Some(Pass::Ended));
    assert_eq!(w.last_pass_move(), ("hung".to_string(), "app".to_string()));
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
        auto_work: prw_core::check::AutoWork {
            fix: true,
            push: true,
        },
        auto_branch: prw_core::check::AutoBranch {
            merge: false,
            rebase: false,
        },
    };
    Act::settle(
        &mut ctx,
        &state_dir,
        &prw_core::sessions::MockSessions::new(),
        &prw_core::programs::MockPrograms::new(),
        &prw_core::claudelink::MockClaudeLink::new(),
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

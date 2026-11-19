use prw_core::door::Call;
use prw_core::session::Kind;
use prw_core::store;
use prw_core::table::Registry;

use super::*;

const PR_KEY: &str = "acme-orders#171";
const BEGAN: i64 = 1_000_000;

/// A made-up world in a folder of its own: the PR `PR_KEY`, with the finding `f1`, a pass and a review session on it as
/// each test makes them. `each` is the read of one key `minutes` after `BEGAN`.
struct World {
    conn: prw_core::store::Connection,
    ctx_reg: Registry,
    dir: std::path::PathBuf,
}

impl World {
    fn new(name: &str) -> World {
        let dir = std::env::temp_dir().join(format!("prw-rv-reread-{}-{name}", std::process::id()));
        let conn = store::open(&dir.join("pr-watch.db")).unwrap();
        let mut ctx_reg = Registry::default();
        prw_pr::register(&mut ctx_reg);
        crate::register(&mut ctx_reg);
        World { conn, ctx_reg, dir }
    }

    fn send(&mut self, tbl: &str, key: &str, event: &str, by: &str) {
        let call = Call {
            tbl,
            key,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        };
        call.send(&mut self.conn, &self.ctx_reg, BEGAN).unwrap();
    }

    fn pr(&mut self) {
        for (event, by) in [("seen_draft", "check"), ("new_head", "app")] {
            self.send("pr", PR_KEY, event, by);
        }
    }

    fn item(&mut self, event: &str) -> String {
        let key = format!("{PR_KEY}/f1");
        prw_core::keep::Keep::on(&self.conn)
            .put_item(PR_KEY, "f1", "finding")
            .unwrap();
        self.send("item", &key, "found", "session:review");
        self.send("item", &key, event, "session:review");
        key
    }

    fn session(&mut self, kind: Kind, ended: bool) {
        let record = Record {
            id: "review-1".into(),
            kind,
            pr: PR_KEY.into(),
            host: "review-1".into(),
            ..Record::default()
        };
        Record::claim(&mut self.conn, &record, false).unwrap();
        if ended {
            self.conn
                .execute("UPDATE sessions SET state = 'ended'", [])
                .unwrap();
        }
    }

    fn each(&mut self, tbl: &str, key: &str, minutes: i64) -> Option<String> {
        let state_dir = prw_core::statedir::StateDir::new(&self.dir);
        let mut ctx = Ctx {
            conn: &mut self.conn,
            state_dir: &state_dir,
            reg: &self.ctx_reg,
            now: BEGAN + minutes * 60,
            auto_fix: true,
            auto_push: true,
            auto_merge: false,
        };
        let settings = Settings::of(&state_dir);
        Reread::each(&mut ctx, &settings, tbl, key).unwrap();
        Said::said(ctx.conn, tbl, key, BEGAN)
    }

    fn state(&self, tbl: &str, key: &str) -> String {
        door::Kept::read(&self.conn, tbl, key)
            .unwrap()
            .unwrap()
            .state
    }
}

impl Drop for World {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.dir));
    }
}

#[test]
fn an_asked_item_whose_pr_ended_is_done() {
    let mut w = World::new("pr-ended");
    w.pr();
    w.send("pr", PR_KEY, "merged", "check");
    let key = w.item("ask");
    assert_eq!(w.state("item", &key), "asked");
    let said = w.each("item", &key, 11);
    assert_eq!(said.as_deref(), Some("its PR ended"));
    assert_eq!(w.state("item", &key), "done");
}

#[test]
fn an_asked_item_with_a_pass_coming_is_not_moved() {
    let mut w = World::new("pass-coming");
    w.pr();
    w.send("pass", PR_KEY, "queue", "app");
    let key = w.item("ask");
    let said = w.each("item", &key, 11);
    assert_eq!(said.as_deref(), Some("a review pass is coming"));
    assert_eq!(w.state("item", &key), "asked");
}

#[test]
fn a_paused_pass_whose_session_ended_is_named_and_left_to_the_settle() {
    let mut w = World::new("paused-ended");
    w.pr();
    w.send("pass", PR_KEY, "queue", "app");
    w.send("pass", PR_KEY, "start", "app");
    w.send("pass", PR_KEY, "pause", "you");
    w.session(Kind::Review, true);
    prw_core::keep::Keep::on(&w.conn)
        .note_put("pass-session", PR_KEY, "review-1")
        .unwrap();
    let said = w.each("pass", PR_KEY, 16);
    assert_eq!(
        said.as_deref(),
        Some("its session ended, the review's settle ends the pass")
    );
    assert_eq!(w.state("pass", PR_KEY), "paused");
}

#[test]
fn a_paused_pass_whose_session_lives_says_why_it_waits() {
    let mut w = World::new("paused-lives");
    w.pr();
    w.send("pass", PR_KEY, "queue", "app");
    w.send("pass", PR_KEY, "start", "app");
    w.send("pass", PR_KEY, "pause", "you");
    w.session(Kind::Review, false);
    prw_core::keep::Keep::on(&w.conn)
        .note_put("pass-session", PR_KEY, "review-1")
        .unwrap();
    Hold::put(
        &mut w.conn,
        PR_KEY,
        vec![Hold {
            reason: "pause".into(),
            since: BEGAN,
            until: None,
            limit: None,
        }],
    )
    .unwrap();
    let said = w.each("pass", PR_KEY, 16);
    assert_eq!(
        said.as_deref(),
        Some("its session lives, it is paused by you")
    );
    assert_eq!(w.state("pass", PR_KEY), "paused");
}

#[test]
fn an_item_that_is_not_late_is_not_read() {
    let mut w = World::new("early");
    w.pr();
    let key = w.item("ask");
    assert_eq!(w.each("item", &key, 5), None);
}

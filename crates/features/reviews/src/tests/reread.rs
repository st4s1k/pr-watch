use prw_core::session::Kind;
use prw_store::door::Call;
use prw_store::registry::Registry;
use prw_store::store;

use super::*;

const PR_KEY: &str = "acme-orders#171";
const BEGAN: i64 = 1_000_000;

struct World {
    conn: prw_store::store::Db,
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
        prw_store::keep::Keep::on(&self.conn)
            .put_item(PR_KEY, "f1", "finding")
            .unwrap();
        self.send("item", &key, "found", "session:review");
        self.send("item", &key, event, "session:review");
        key
    }

    fn session(&mut self, kind: Kind, ended: bool) {
        let sid: prw_types::SessionId = "review-1".parse().unwrap();
        let record = Record {
            kind,
            pr: PR_KEY.into(),
            host: Some(sid.clone()),
            ..Record::new(sid)
        };
        Record::claim(&mut self.conn, &record, false).unwrap();
        if ended {
            self.conn
                .write(|tx| tx.exec("UPDATE sessions SET state = 'ended'", []))
                .unwrap();
        }
    }

    fn each(&mut self, tbl: &str, key: &str, minutes: i64) -> Option<String> {
        let state_dir = prw_types::statedir::StateDir::new(&self.dir);
        let mut ctx = Ctx::at(
            &mut self.conn,
            &self.ctx_reg,
            &state_dir,
            BEGAN + minutes * 60,
        );
        ctx.auto_work.fix = true;
        ctx.auto_work.push = true;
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

fn paused_with_its_session_ended_in(w: &mut World, by: &str) {
    w.pr();
    w.send("pass", PR_KEY, "queue", "app");
    w.send("pass", PR_KEY, "start", "app");
    w.send("pass", PR_KEY, "pause", by);
    w.session(Kind::Review, true);
    prw_store::keep::Keep::on(&w.conn)
        .note_put("pass-session", PR_KEY, "review-1")
        .unwrap();
}

fn paused_with_its_session_ended(name: &str, by: &str) -> (Option<String>, String) {
    let mut w = World::new(name);
    paused_with_its_session_ended_in(&mut w, by);
    let said = w.each("pass", PR_KEY, 16);
    (said, w.state("pass", PR_KEY))
}

#[test]
fn a_pass_you_paused_whose_session_ended_says_it_waits_for_your_resume() {
    let (said, state) = paused_with_its_session_ended("paused-ended-you", "you");
    assert_eq!(
        said.as_deref(),
        Some("its session ended, it waits for your Resume")
    );
    assert_eq!(state, "paused");
}

#[test]
fn a_pass_you_paused_that_goes_on_by_itself_says_so_when_its_session_ended() {
    let mut w = World::new("paused-ended-goes-on");
    paused_with_its_session_ended_in(&mut w, "you");
    prw_store::keep::Keep::on(&w.conn)
        .note_put(crate::rules::pass::RESUME_NOTE, PR_KEY, "orders#8")
        .unwrap();
    assert_eq!(
        w.each("pass", PR_KEY, 16).as_deref(),
        Some("its session ended, it goes on in a new one at the next free worker")
    );
}

#[test]
fn a_pass_the_app_paused_whose_session_ended_is_left_to_the_settle_to_send_on() {
    let (said, state) = paused_with_its_session_ended("paused-ended-app", "app");
    assert_eq!(
        said.as_deref(),
        Some("its session ended, the review's settle sends it on")
    );
    assert_eq!(state, "paused");
}

#[test]
fn a_paused_pass_whose_session_lives_says_why_it_waits() {
    let mut w = World::new("paused-lives");
    w.pr();
    w.send("pass", PR_KEY, "queue", "app");
    w.send("pass", PR_KEY, "start", "app");
    w.send("pass", PR_KEY, "pause", "you");
    w.session(Kind::Review, false);
    prw_store::keep::Keep::on(&w.conn)
        .note_put("pass-session", PR_KEY, "review-1")
        .unwrap();
    Hold::put(
        &mut w.conn,
        PR_KEY,
        vec![Hold {
            reason: Reason::Pause,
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

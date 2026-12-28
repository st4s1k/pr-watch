use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use prw_core::session::{ClientError, Kind, StartError};
use prw_core::state::table_of;
use prw_core::table::Who;
use prw_sessions::record::Record;
use prw_store::door::Call;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::{self, Db};
use prw_types::claim::Holder;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::event::StepEvent;
use crate::flow::{Flow, TABLE};
use crate::listing::Listing;
use crate::prs::TicketPrs;
use crate::read::Read;
use crate::runparts::{branches_named, keep_unread_session, programs_with_claude, RunParts};
use crate::stage::Stage;
use crate::step::Step;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;
use crate::work::Work;

const SIBLING: &str = "PRJ-21";
const KEY: &str = "PRJ-22";
const T0: i64 = 1_762_074_000;
const MINUTE: i64 = 60;
const SESSION_HOST_DOWN: fn() -> Result<(), StartError> =
    || Err(StartError::EndedAtOnce("exit 1".into()));
const STARTS: fn() -> Result<(), StartError> = || Ok(());

struct World {
    path: PathBuf,
    dir: StateDir,
    conn: Db,
    reg: Registry,
    tries: Arc<AtomicUsize>,
    yours: bool,
}

impl World {
    fn new(name: &str) -> Self {
        let path = prw_types::fresh_dir(&format!("prw-owed-plan-{name}"));
        std::env::set_var("HOME", &path);
        std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
        let dir = StateDir::new(&path);
        std::fs::write(
            dir.config(),
            json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
        )
        .unwrap();
        let skill = dir.session_skills().join("skills/prw-pr-implement");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
        let checkout = path.join("checkout");
        std::fs::create_dir_all(&checkout).unwrap();
        std::fs::write(checkout.join(".git"), "gitdir: /fake").unwrap();
        let mut conn = store::open(&dir.db()).unwrap();
        let mut reg = Registry::default();
        crate::register(&mut reg);
        prw_pr::register(&mut reg);
        reg.add(table_of::<Step>());
        Work {
            repo: "orders".into(),
            folder: checkout.display().to_string(),
            branch: String::new(),
        }
        .keep(&mut conn, KEY)
        .unwrap();
        Self {
            path,
            dir,
            conn,
            reg,
            tries: Arc::default(),
            yours: true,
        }
    }

    fn waiting(name: &str) -> Self {
        let mut world = Self::new(name);
        world.go(KEY, &["wait"]);
        world.go(SIBLING, &["plan"]);
        world
    }

    fn quit_before_the_start(name: &str) -> Self {
        let mut world = Self::new(name);
        world.go(KEY, &["plan"]);
        world.owe(0);
        world
    }

    fn go(&mut self, key: &str, events: &[&str]) {
        for event in events {
            Call {
                tbl: TABLE,
                key,
                event,
                by: "session:S-plan",
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(&mut self.conn, &self.reg, T0)
            .unwrap();
        }
    }

    fn keep_live_session(&mut self) {
        let id: prw_types::SessionId = "PRJ-22-orders-plan".parse().unwrap();
        let record = Record {
            kind: Kind::Plan,
            key: prw_sessions::SessionKey::parse(KEY),
            host: Some(id.clone()),
            ..Record::new(id)
        };
        Record::claim(&mut self.conn, &record, false).unwrap();
        self.conn
            .write(|tx| tx.exec("UPDATE sessions SET state = 'working'", []))
            .unwrap();
    }

    fn owe(&self, failed_at: i64) {
        keep::Keep::on(&self.conn)
            .note_put("owes-plan", KEY, &failed_at.to_string())
            .unwrap();
    }

    fn owed(&self) -> Option<String> {
        keep::Keep::on(&self.conn)
            .note_get("owes-plan", KEY)
            .unwrap()
    }

    fn data(&self, sibling: &str) -> Value {
        json!({"rows": [
            {"key": "PRJ-20", "title": "Story", "mine": true, "components": [], "category": "indeterminate"},
            {"key": SIBLING, "title": "First", "mine": true, "components": [], "category": sibling,
             "subtask": true, "parent": {"key": "PRJ-20"}},
            {"key": KEY, "title": "Second", "mine": self.yours, "components": [], "category": "indeterminate",
             "subtask": true, "parent": {"key": "PRJ-20"}},
        ]})
    }

    fn with_run<R>(
        &mut self,
        answer: fn() -> Result<(), StartError>,
        run: impl FnOnce(&TicketRun<'_>, &mut Db, &Registry) -> R,
    ) -> R {
        let tries = Arc::clone(&self.tries);
        let mut parts = RunParts::with_sessions(|sessions| {
            sessions.expect_list().returning(Vec::new);
            sessions
                .expect_info()
                .returning(|id| Err(ClientError::NotRunning(id.to_string())));
            sessions.expect_start().returning(move |_, _, _, _| {
                tries.fetch_add(1, Ordering::Relaxed);
                answer()
            });
            sessions.expect_end().returning(|_| Ok(()));
        });
        parts.programs = programs_with_claude();
        let host = branches_named(.., &[]);
        let ticket_run = TicketRun {
            branches: Some(&host),
            ..parts.run(&self.dir, None)
        };
        run(&ticket_run, &mut self.conn, &self.reg)
    }

    fn check(&mut self, now: i64, answer: fn() -> Result<(), StartError>) -> Vec<String> {
        self.check_beside("done", now, answer)
    }

    fn check_beside(
        &mut self,
        sibling: &str,
        now: i64,
        answer: fn() -> Result<(), StartError>,
    ) -> Vec<String> {
        let data = self.data(sibling);
        Read::keep(&mut self.conn, Arc::new(data.clone()));
        self.with_run(answer, |run, conn, reg| {
            let live = Record::live(conn).unwrap_or_default();
            Flow { run, reg, now }.follow_on(
                conn,
                &data,
                &prw_pr::pictureshelf::PictureShelf::new(),
                &live,
                &Listing::Read {
                    named: std::collections::BTreeMap::new(),
                    failed: Vec::new(),
                },
            )
        })
    }

    fn step(&self) -> Option<Step> {
        Ticket::of(&self.conn, KEY).step()
    }

    fn tries(&self) -> usize {
        self.tries.load(Ordering::Relaxed)
    }

    fn live(&self) -> Vec<Kind> {
        let live = Ticket::of(&self.conn, KEY).sessions(&self.conn).unwrap();
        live.iter().map(|one| one.kind).collect()
    }

    fn text(&self) -> String {
        let line = Stage {
            conn: &self.conn,
            key: KEY,
            prs: &TicketPrs::read(&self.conn),
        }
        .of(&self.dir, None, None, false, None)
        .unwrap();
        line["text"].as_str().unwrap().to_string()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[test]
fn a_freed_subtask_whose_plan_did_not_start_is_tried_again_after_ten_minutes() {
    let mut world = World::waiting("retry");
    world.check_beside("indeterminate", T0, STARTS);
    assert_eq!(world.step(), Some(Step::Waits), "its sibling is open");

    let failed_at = T0 + MINUTE;
    let lines = world.check(failed_at, SESSION_HOST_DOWN);
    assert_eq!(world.step(), Some(Step::Plan), "{lines:?}");
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("PRJ-22: its plan did not start: ")),
        "{lines:?}"
    );
    assert_eq!((world.tries(), world.live()), (1, vec![]));
    assert_eq!(world.owed(), Some(failed_at.to_string()));

    world.check(failed_at + 5 * MINUTE, STARTS);
    assert_eq!((world.tries(), world.live()), (1, vec![]));

    world.check(failed_at + 10 * MINUTE, STARTS);
    assert_eq!((world.tries(), world.live()), (2, vec![Kind::Plan]));
    assert_eq!(world.owed(), None);

    world.check(failed_at + 30 * MINUTE, STARTS);
    assert_eq!(world.tries(), 2, "one plan session is enough");
}

#[test]
fn a_try_that_fails_again_waits_ten_minutes_more() {
    let mut world = World::quit_before_the_start("fails-again");
    world.owe(T0);
    let again = T0 + 10 * MINUTE;

    world.check(again, SESSION_HOST_DOWN);
    world.check(again + 9 * MINUTE, STARTS);

    assert_eq!((world.tries(), world.live()), (1, vec![]));
    assert_eq!(world.owed(), Some(again.to_string()));
}

#[test]
fn a_freed_subtask_whose_plan_starts_at_once_owes_nothing() {
    let mut world = World::waiting("at-once");

    let lines = world.check(T0 + MINUTE, STARTS);

    assert_eq!((world.tries(), world.live()), (1, vec![Kind::Plan]));
    assert_eq!(world.owed(), None, "{lines:?}");
}

#[test]
fn a_plan_the_app_quit_before_starting_begins_at_the_next_check() {
    let mut world = World::quit_before_the_start("quit");

    world.check(T0 + MINUTE, STARTS);

    assert_eq!((world.tries(), world.live()), (1, vec![Kind::Plan]));
    assert_eq!(world.owed(), None);
}

#[test]
fn a_ticket_with_a_live_session_or_past_its_plan_owes_none() {
    let mut live = World::quit_before_the_start("live");
    live.keep_live_session();
    let mut stopped = World::quit_before_the_start("stopped");
    Ticket::of(&stopped.conn, KEY)
        .move_as(
            &mut stopped.conn,
            &stopped.reg,
            StepEvent::Stop,
            Who::You,
            None,
            T0,
        )
        .unwrap();
    for world in [&mut live, &mut stopped] {
        world.check(T0 + MINUTE, STARTS);
        assert_eq!((world.tries(), world.owed()), (0, None));
    }
}

#[test]
fn an_owed_plan_waits_while_its_ticket_is_not_yours_or_its_sessions_cannot_be_read() {
    let mut theirs = World::quit_before_the_start("theirs");
    theirs.yours = false;
    let mut unread = World::quit_before_the_start("unread");
    keep_unread_session(&unread.conn, "PRJ-22-orders-unread", KEY);
    for world in [&mut theirs, &mut unread] {
        world.check(T0 + MINUTE, STARTS);
        assert_eq!((world.tries(), world.owed()), (0, Some("0".into())));
    }
}

#[test]
fn a_waiting_subtask_that_went_to_someone_else_is_not_planned() {
    let mut world = World::waiting("reassigned");
    world.yours = false;

    world.check(T0 + MINUTE, STARTS);
    assert_eq!((world.tries(), world.step()), (0, Some(Step::Waits)));

    world.check(T0 + 2 * MINUTE, STARTS);
    assert_eq!((world.tries(), world.step()), (0, Some(Step::NotYours)));
}

#[test]
fn a_ticket_given_back_whose_plan_did_not_start_is_tried_again() {
    let mut world = World::new("given-back");
    world.go(KEY, &["plan"]);
    let kept = Arc::new(world.data("done"));
    Read::keep(&mut world.conn, kept);
    let given_at = T0 + MINUTE;

    world.with_run(SESSION_HOST_DOWN, |run, conn, reg| {
        let claims = run.claims();
        claims.claim(reg, conn, KEY, Holder::Terminal, T0).unwrap();
        claims.unclaim(reg, conn, KEY, given_at).unwrap();
    });
    assert_eq!((world.tries(), world.step()), (1, Some(Step::Plan)));
    assert_eq!(world.owed(), Some(given_at.to_string()));

    world.check(given_at + 5 * MINUTE, STARTS);
    assert_eq!((world.tries(), world.live()), (1, vec![]));

    world.check(given_at + 10 * MINUTE, STARTS);
    assert_eq!((world.tries(), world.live()), (2, vec![Kind::Plan]));
    assert_eq!(world.owed(), None);
}

#[test]
fn an_owed_plan_says_pr_watch_has_the_ticket_until_a_session_is_on_it() {
    let mut world = World::quit_before_the_start("said");
    assert_eq!(world.text(), "Planning · PR Watch");

    world.go(KEY, &["written"]);
    assert_eq!(world.text(), "Plan ready · yours", "the note is left over");

    let mut world = World::quit_before_the_start("said-live");
    world.keep_live_session();
    assert_eq!(world.text(), "Planning · working");
}

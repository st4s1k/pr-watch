use super::*;
use crate::flow::TABLE;
use crate::prs::TicketPrs;
use crate::read::Read;
use crate::say::OwnerLine;
use crate::stage::Stage;
use crate::ticketrun::TicketRun;
use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_store::door::Call;
use prw_store::store;
use std::path::PathBuf;

const KEY: &str = "PRJ-7";
const T0: i64 = 1_762_074_000;

struct World {
    path: PathBuf,
    dir: StateDir,
    conn: Db,
    reg: Registry,
}

impl World {
    fn new(name: &str, plan: &str) -> Self {
        let path = std::env::temp_dir().join(format!("prw-steps-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let dir = StateDir::new(&path);
        std::fs::write(
            dir.config(),
            json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
        )
        .unwrap();
        let mut conn = store::open(&dir.db()).unwrap();
        let mut reg = Registry::default();
        crate::register(&mut reg);
        Read::keep(
            &mut conn,
            &json!({"rows": [{"key": KEY, "title": "Check refunds", "mine": true, "category": "indeterminate", "components": []}]}),
        );
        for (event, by) in [("read", "you"), ("plan", "session:p")] {
            Call {
                tbl: TABLE,
                key: KEY,
                event,
                by,
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(&mut conn, &reg, T0)
            .unwrap();
        }
        let world = Self {
            path,
            dir,
            conn,
            reg,
        };
        world.plan(plan);
        world
    }

    fn plan(&self, plan: &str) {
        let work = self.dir.ticket_work(&KEY.parse().unwrap());
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(work.join("plan.md"), plan).unwrap();
    }

    fn steps(&self) -> Steps {
        Steps::of(&self.dir, &self.conn, KEY)
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

struct Mocks {
    sessions: MockSessions,
    programs: MockPrograms,
    claude: MockProvider,
    notifier: MockNotifier,
}

impl Mocks {
    fn new() -> Self {
        Self {
            sessions: MockSessions::new(),
            programs: MockPrograms::new(),
            claude: MockProvider::new(),
            notifier: MockNotifier::new(),
        }
    }

    fn run<'a>(&'a self, dir: &'a StateDir) -> TicketRun<'a> {
        TicketRun {
            state_dir: dir,
            sessions: &self.sessions,
            programs: &self.programs,
            claude: &self.claude,
            notifier: &self.notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        }
    }
}

const THREE: &str =
    "## Steps\n\n- You: Sign the form\n- You: Check the refund flow on staging\n- You: Tell support\n";

#[test]
fn no_agent_step_left_is_your_own_task() {
    let mut world = World::new("own", THREE);
    let mocks = Mocks::new();
    let run = mocks.run(&world.dir);
    let claims = run.claims();
    assert!(world.steps().yours_only());

    let said = Steps::own_if_yours(&claims, &world.reg, &mut world.conn, KEY, T0 + 60);
    assert!(said.is_some_and(|said| said.contains("your own task")));
    assert_eq!(Claims::own_task(&world.conn, KEY).as_deref(), Some(WHY));

    Steps::tick(&world.conn, KEY, "Sign the form", true).unwrap();
    assert_eq!(world.steps().line().as_deref(), Some("2 of 3 steps left"));
    Steps::tick(&world.conn, KEY, "Tell support", true).unwrap();
    assert_eq!(
        world.steps().line().as_deref(),
        Some("1 step left: check the refund flow on staging")
    );

    let mut mixed = World::new("own-mixed", "- Agent: Add the flag\n- You: Tell support\n");
    let run = mocks.run(&mixed.dir);
    let claims = run.claims();
    assert_eq!(
        Steps::own_if_yours(&claims, &mixed.reg, &mut mixed.conn, KEY, T0 + 60),
        None
    );
    assert_eq!(Claims::own_task(&mixed.conn, KEY), None);
}

#[test]
fn an_own_task_with_steps_says_yours() {
    let mut world = World::new("says", THREE);
    let mocks = Mocks::new();
    let run = mocks.run(&world.dir);
    let claims = run.claims();
    Steps::own_if_yours(&claims, &world.reg, &mut world.conn, KEY, T0 + 60).unwrap();

    let plan = Plan::of(&world.dir, KEY);
    let said = OwnerLine {
        state_dir: &world.dir,
        key: KEY,
        plan: &plan,
        prs: &TicketPrs::default(),
    }
    .of(&world.conn, None);
    assert_eq!(said["owner"], "Yours ·");
    assert_eq!(said["say"], "3 of 3 steps left");
    assert_eq!(said["tone"], "you");

    let stage = Stage {
        conn: &world.conn,
        key: KEY,
        prs: &TicketPrs::default(),
    }
    .of(&world.dir, None, false, None)
    .unwrap();
    assert_eq!(stage["text"], "Yours · 3 of 3 steps left");
}

const MIXED: &str = "## Steps\n\n- Agent: Build the cap\n- You: Check the cap on staging\n";
const CHECKED: &str =
    "## Steps\n\n- Agent: Build the cap\n- You: Check the cap on staging\n\n- [planned] The cap holds\n";

fn pr(merged: bool) -> Pr {
    Pr {
        repo: "orders".into(),
        number: prw_types::PrNumber::new(412),
        merged,
        closed: merged,
    }
}

#[test]
fn owner_words_show_only_on_a_mixed_ticket() {
    let mixed = World::new("mixed", MIXED);
    assert_eq!(
        mixed.steps().shown(&mixed.dir, &mixed.conn, KEY, &[])["mixed"],
        true
    );
    let yours = World::new("yours-only", THREE);
    assert_eq!(
        yours.steps().shown(&yours.dir, &yours.conn, KEY, &[])["mixed"],
        false
    );
}

#[test]
fn an_agent_step_is_done_or_working_and_a_you_step_has_a_tick() {
    let mut world = World::new("states", MIXED);
    let states = |world: &World, prs: &[Pr]| -> Vec<Value> {
        let shown = world.steps().shown(&world.dir, &world.conn, KEY, prs);
        shown["list"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| one["state"].clone())
            .collect()
    };
    assert_eq!(states(&world, &[]), [json!(""), json!("open")]);
    assert_eq!(states(&world, &[pr(true)]), [json!("done"), json!("open")]);
    let live = prw_sessions::record::Record {
        kind: prw_core::session::Kind::Build,
        key: prw_sessions::SessionKey::parse(KEY),
        host: Some("PRJ-7-orders-build".parse().unwrap()),
        ..prw_sessions::record::Record::new("PRJ-7-orders-build".parse().unwrap())
    };
    prw_sessions::record::Record::claim(&mut world.conn, &live, false).unwrap();
    Steps::tick(&world.conn, KEY, "Check the cap on staging", true).unwrap();
    assert_eq!(
        states(&world, &[pr(false)]),
        [json!("working"), json!("ticked")]
    );
}

#[test]
fn a_tick_is_kept_and_follows_the_words() {
    let world = World::new("kept", THREE);
    Steps::tick(&world.conn, KEY, "Sign the form", true).unwrap();
    Steps::tick(&world.conn, KEY, "Tell support", true).unwrap();
    let again = store::open(&world.dir.db()).unwrap();
    let ticked = |conn: &Db| -> Vec<bool> {
        Steps::of(&world.dir, conn, KEY)
            .list
            .iter()
            .map(|step| step.ticked)
            .collect()
    };
    assert_eq!(ticked(&again), [true, false, true]);

    world.plan(
        "- You: Sign the form\n- You: Check the refund flow\n- You: Tell support and sales\n",
    );
    assert_eq!(ticked(&again), [true, false, false]);
    Steps::tick(&again, KEY, "Sign the form", false).unwrap();
    assert_eq!(ticked(&world.conn), [false, false, false]);
}

fn an_open_pr(conn: &Db) {
    let picture = prw_pr::picture::Picture {
        mine: true,
        author: "me".into(),
        ticket: KEY.parse().ok(),
        ..Default::default()
    };
    keep::Keep::on(conn)
        .put_picture(
            prw_pr::engine::PR,
            "orders#412",
            T0,
            &serde_json::to_string(&picture).unwrap(),
        )
        .unwrap();
}

#[test]
fn giving_the_last_agent_step_makes_an_own_task() {
    let mut world = World::new("give", CHECKED);
    let mocks = Mocks::new();
    let run = mocks.run(&world.dir);
    let claims = run.claims();
    Steps::give(
        &claims,
        &world.reg,
        &mut world.conn,
        KEY,
        "Build the cap",
        T0 + 60,
    )
    .unwrap();
    assert_eq!(world.steps().list[0].by, By::You);
    assert!(world.steps().yours_only());
    assert_eq!(Claims::own_task(&world.conn, KEY).as_deref(), Some(WHY));
    assert_eq!(
        world.steps().told().as_deref(),
        Some("Your user set these steps' owners: Build the cap is You. Keep them so in plan.md.")
    );

    an_open_pr(&world.conn);
    let said = Steps::give(
        &claims,
        &world.reg,
        &mut world.conn,
        KEY,
        "Build the cap",
        T0 + 120,
    )
    .unwrap();
    assert_eq!(said, "PRJ-7: Build the cap · Agent");
    assert_eq!(world.steps().list[0].by, By::Agent);
    assert_eq!(Claims::own_task(&world.conn, KEY), None);
    assert_eq!(world.steps().told(), None);
}

#[test]
fn a_press_hands_over_a_step_the_new_plan_already_gives_you() {
    let mut world = World::new("give-kept", MIXED);
    let mocks = Mocks::new();
    let run = mocks.run(&world.dir);
    let claims = run.claims();
    Steps::give(
        &claims,
        &world.reg,
        &mut world.conn,
        KEY,
        "Build the cap",
        T0 + 60,
    )
    .unwrap();
    world.plan("## Steps\n\n- You: Build the cap\n- You: Check the cap on staging\n");
    an_open_pr(&world.conn);

    let said = Steps::give(
        &claims,
        &world.reg,
        &mut world.conn,
        KEY,
        "Build the cap",
        T0 + 120,
    )
    .unwrap();

    assert_eq!(said, "PRJ-7: Build the cap · Agent");
    assert_eq!(world.steps().list[0].by, By::Agent);
    assert_eq!(Claims::own_task(&world.conn, KEY), None);
}

#[test]
fn one_pr_link_and_none_on_a_step() {
    let world = World::new("link", MIXED);
    let shown = world
        .steps()
        .shown(&world.dir, &world.conn, KEY, &[pr(true), pr(false)]);
    assert_eq!(shown["pr"]["text"], "orders#412");
    assert_eq!(
        shown["pr"]["url"],
        "https://github.com/acme/orders/pull/412"
    );
    for step in shown["list"].as_array().unwrap() {
        assert_eq!(step.as_object().unwrap().len(), 3, "{step}");
        assert!(step.get("pr").is_none() && step.get("url").is_none());
    }
}

#[test]
fn done_is_off_until_every_you_step_is_ticked() {
    let mut world = World::new("done", "- You: Sign the form\n- You: Tell support\n");
    let done =
        |world: &World| world.steps().shown(&world.dir, &world.conn, KEY, &[])["done"].clone();
    assert_eq!(done(&world), "");
    let mocks = Mocks::new();
    let run = mocks.run(&world.dir);
    let claims = run.claims();
    Steps::own_if_yours(&claims, &world.reg, &mut world.conn, KEY, T0 + 60).unwrap();

    Steps::tick(&world.conn, KEY, "Sign the form", true).unwrap();
    assert_eq!(done(&world), "off");
    let refused = Steps::press_done(&world.dir, &world.conn, KEY).unwrap_err();
    assert_eq!(refused.to_string(), "Tick every step first.");
    assert!(!Steps::pressed(&world.conn, KEY));

    Steps::tick(&world.conn, KEY, "Tell support", true).unwrap();
    assert_eq!(done(&world), "on");
    Steps::press_done(&world.dir, &world.conn, KEY).unwrap();
    assert!(Steps::pressed(&world.conn, KEY));
    assert_eq!(done(&world), "");
}

#[test]
fn a_new_plan_or_a_reopen_clears_done() {
    let mut world = World::new("undone", "- You: Sign the form\n");
    let mocks = Mocks::new();
    let run = mocks.run(&world.dir);
    let claims = run.claims();
    Steps::own_if_yours(&claims, &world.reg, &mut world.conn, KEY, T0 + 60).unwrap();
    Steps::tick(&world.conn, KEY, "Sign the form", true).unwrap();
    Steps::press_done(&world.dir, &world.conn, KEY).unwrap();
    assert!(Steps::pressed(&world.conn, KEY));

    world.plan("- You: Sign the form\n- You: Call the bank\n");
    Steps::planned(&claims, &world.reg, &mut world.conn, KEY, T0 + 120).unwrap();
    assert!(!Steps::pressed(&world.conn, KEY));

    Steps::tick(&world.conn, KEY, "Call the bank", true).unwrap();
    Steps::press_done(&world.dir, &world.conn, KEY).unwrap();
    assert!(Steps::pressed(&world.conn, KEY));
    crate::reopen::Reopen {
        state_dir: &world.dir,
        key: KEY,
    }
    .restart(&mut world.conn)
    .unwrap();
    assert!(!Steps::pressed(&world.conn, KEY));
}

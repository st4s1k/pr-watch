use super::*;
use crate::flow::TABLE;
use crate::prs::TicketPrs;
use crate::read::Read;
use crate::runparts::RunParts;
use crate::say::OwnerLine;
use crate::stage::Stage;
use prw_sessions::lane::Direct;
use prw_store::door::Call;
use prw_store::store;
use prw_store::testhelp::TestDb;
use prw_types::fresh_dir;
use std::path::PathBuf;
use std::sync::Arc;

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
        let path = fresh_dir(&format!("prw-steps-{name}"));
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
            Arc::new(
                json!({"rows": [{"key": KEY, "title": "Check refunds", "mine": true, "category": "indeterminate", "components": []}]}),
            ),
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

    fn give(&mut self, mocks: &RunParts, now: i64) -> Result<String, Error> {
        let (reg, dir) = (Arc::new(self.reg.clone()), self.dir.clone());
        let run = mocks.run(&dir, None);
        Steps::give_in(
            &run.claims(),
            &Direct::on(&mut self.conn),
            &reg,
            KEY,
            "Build the cap",
            now,
        )
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

const THREE: &str =
    "## Steps\n\n- You: Sign the form\n- You: Check the refund flow on staging\n- You: Tell support\n";

#[test]
fn the_line_counts_the_steps_of_yours_that_are_left() {
    let world = World::new("own", THREE);
    assert!(world.steps().yours_only());

    Steps::tick(&world.conn, KEY, "Sign the form", true).unwrap();
    assert_eq!(world.steps().line().as_deref(), Some("2 of 3 steps left"));
    Steps::tick(&world.conn, KEY, "Tell support", true).unwrap();
    assert_eq!(
        world.steps().line().as_deref(),
        Some("1 step left: check the refund flow on staging")
    );
}

#[test]
fn a_step_given_while_another_agent_step_is_left_makes_no_own_task() {
    let mut mixed = World::new(
        "own-mixed",
        "- Agent: Build the cap\n- Agent: Add the flag\n- You: Tell support\n",
    );
    mixed.give(&RunParts::new(), T0 + 60).unwrap();
    assert!(!mixed.steps().yours_only());
    assert_eq!(Claims::own_task(&mixed.conn, KEY), None);
}

#[test]
fn an_own_task_with_steps_says_yours() {
    let mut world = World::new("says", THREE);
    let mocks = RunParts::new();
    let run = mocks.run(&world.dir, None);
    let claims = run.claims();
    claims
        .own(&world.reg, &mut world.conn, KEY, BY, WHY, T0 + 60)
        .unwrap();

    let plan = Plan::of(&world.dir, KEY);
    let said = OwnerLine {
        state_dir: &world.dir,
        key: KEY,
        plan: &plan,
        prs: &TicketPrs::default(),
    }
    .of(&world.conn, None, None);
    assert_eq!(said["owner"], "Yours ·");
    assert_eq!(said["say"], "3 of 3 steps left");
    assert_eq!(said["tone"], "you");

    let stage = Stage {
        conn: &world.conn,
        key: KEY,
        prs: &TicketPrs::default(),
    }
    .of(&world.dir, None, None, false, None)
    .unwrap();
    assert_eq!(stage["text"], "Yours · 3 of 3 steps left");
}

#[test]
fn a_closed_subtask_says_no_own_task_and_no_steps_left() {
    let mut world = World::new("closed", THREE);
    let mocks = RunParts::new();
    let run = mocks.run(&world.dir, None);
    run.claims()
        .own(&world.reg, &mut world.conn, KEY, BY, WHY, T0 + 60)
        .unwrap();
    let plan = Plan::of(&world.dir, KEY);
    let owner = OwnerLine {
        state_dir: &world.dir,
        key: KEY,
        plan: &plan,
        prs: &TicketPrs::default(),
    };
    let stage = Stage {
        conn: &world.conn,
        key: KEY,
        prs: &TicketPrs::default(),
    };
    let closed = json!({"key": KEY, "category": "done"});
    let open = json!({"key": KEY, "category": "indeterminate"});

    let said = owner.of(&world.conn, Some(&closed), None);
    assert_eq!(said["tone"], "");
    assert_eq!(said["say"], "the delivery is done.");
    assert_eq!(stage.of(&world.dir, Some(&closed), None, false, None), None);

    let said = owner.of(&world.conn, Some(&open), None);
    assert_eq!(said["tone"], "you");
    let line = stage.of(&world.dir, Some(&open), None, false, None);
    assert_eq!(line.unwrap()["text"], "Yours · 3 of 3 steps left");
}

#[test]
fn a_jira_blocked_own_task_says_its_jira_blocker_and_stays_out_of_yours() {
    let mut world = World::new("blocked", THREE);
    let mocks = RunParts::new();
    let run = mocks.run(&world.dir, None);
    run.claims()
        .own(&world.reg, &mut world.conn, KEY, BY, WHY, T0 + 60)
        .unwrap();
    let plan = Plan::of(&world.dir, KEY);
    let owner = OwnerLine {
        state_dir: &world.dir,
        key: KEY,
        plan: &plan,
        prs: &TicketPrs::default(),
    };
    let stage = Stage {
        conn: &world.conn,
        key: KEY,
        prs: &TicketPrs::default(),
    };
    let blocked = json!({"key": KEY, "category": "indeterminate",
        "blockedBy": [{"key": "PRJ-99", "word": "is blocked by", "status": "To Do", "url": "https://jira.example/browse/PRJ-99"}]});

    let said = owner.of(&world.conn, Some(&blocked), None);
    assert_eq!(said["say"], "Jira: is blocked by PRJ-99 · To Do");
    assert_eq!(said["tone"], "");
    assert_eq!(said["href"], "https://jira.example/browse/PRJ-99");
    assert_eq!(
        stage.of(&world.dir, Some(&blocked), None, false, None),
        None
    );
}

#[test]
fn a_jira_blocked_status_or_flagged_own_task_stays_out_of_yours() {
    let mut world = World::new("held-in-jira", THREE);
    let mocks = RunParts::new();
    let run = mocks.run(&world.dir, None);
    run.claims()
        .own(&world.reg, &mut world.conn, KEY, BY, WHY, T0 + 60)
        .unwrap();
    let plan = Plan::of(&world.dir, KEY);
    let owner = OwnerLine {
        state_dir: &world.dir,
        key: KEY,
        plan: &plan,
        prs: &TicketPrs::default(),
    };
    let stage = Stage {
        conn: &world.conn,
        key: KEY,
        prs: &TicketPrs::default(),
    };

    let blocked_status = json!({
        "key": KEY,
        "status": "Blocked",
        "category": "indeterminate",
        "flagged": false
    });
    let said = owner.of(&world.conn, Some(&blocked_status), None);
    assert_eq!(said["say"], "Jira: Blocked");
    assert_eq!(said["owner"], "Nothing for you now:");
    assert_eq!(said["tone"], "");
    assert_eq!(
        stage.of(&world.dir, Some(&blocked_status), None, false, None),
        None
    );

    let flagged = json!({
        "key": KEY,
        "status": "In Progress",
        "category": "indeterminate",
        "flagged": true
    });
    let said = owner.of(&world.conn, Some(&flagged), None);
    assert_eq!(said["say"], "Jira: Flagged");
    assert_eq!(said["owner"], "Nothing for you now:");
    assert_eq!(said["tone"], "");
    assert_eq!(
        stage.of(&world.dir, Some(&flagged), None, false, None),
        None
    );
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
        state_since: None,
    }
}

#[test]
fn shown_lists_step_owners_without_gating_on_mixed() {
    let owners = |world: &World| -> Vec<String> {
        let shown = world.steps().shown(&world.dir, &world.conn, KEY, &[]);
        assert!(shown["mixed"].is_null());
        shown["list"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| one["by"].as_str().unwrap().to_string())
            .collect()
    };
    let mixed = World::new("mixed", MIXED);
    assert_eq!(owners(&mixed), ["agent", "you"]);
    let yours = World::new("yours-only", THREE);
    assert_eq!(owners(&yours), ["you", "you", "you"]);
    let agents = World::new(
        "agents-only",
        "## Steps\n\n- Agent: Build the cap\n- Agent: Add the flag\n",
    );
    assert_eq!(owners(&agents), ["agent", "agent"]);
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

fn kept_note(conn: &Db) -> Option<String> {
    keep::Keep::on(conn).note_get(KIND, KEY).unwrap()
}

#[test]
fn a_press_on_steps_that_cannot_be_read_is_refused_and_keeps_them() {
    let world = World::new("unread", THREE);
    Steps::tick(&world.conn, KEY, "Sign the form", true).unwrap();
    Steps::tick(&world.conn, KEY, "Tell support", true).unwrap();
    let before = kept_note(&world.conn);

    TestDb::hide_note(&world.conn, KIND, KEY).unwrap();
    let ticked = Steps::tick(&world.conn, KEY, "Check the refund flow on staging", true);
    let undone = Steps::undone(&world.conn, KEY);
    let done = Steps::press_done(&world.dir, &world.conn, KEY);
    TestDb::show_note(&world.conn, KIND, KEY).unwrap();

    assert!(ticked.is_err());
    assert!(undone.is_err());
    assert!(!matches!(&done, Ok(_) | Err(Error::Refused(_))), "{done:?}");
    assert_eq!(kept_note(&world.conn), before);
}

#[test]
fn a_step_whose_owner_cannot_be_read_changes_no_hands() {
    let mut world = World::new("give-unread", CHECKED);
    let mocks = RunParts::new();
    world.give(&mocks, T0 + 60).unwrap();
    let before = kept_note(&world.conn);

    TestDb::hide_note(&world.conn, KIND, KEY).unwrap();
    let given = world.give(&mocks, T0 + 120);
    let builds = Steps::builds(&world.dir, &world.conn, KEY);
    TestDb::show_note(&world.conn, KIND, KEY).unwrap();

    assert!(given.is_err(), "{given:?}");
    assert!(
        !matches!(&builds, Ok(()) | Err(Error::Refused(_))),
        "{builds:?}"
    );
    assert_eq!(kept_note(&world.conn), before);
    assert_eq!(Claims::own_task(&world.conn, KEY).as_deref(), Some(WHY));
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
    let mocks = RunParts::new();
    world.give(&mocks, T0 + 60).unwrap();
    assert_eq!(world.steps().list[0].by, By::You);
    assert!(world.steps().yours_only());
    assert_eq!(Claims::own_task(&world.conn, KEY).as_deref(), Some(WHY));
    assert_eq!(
        world.steps().told().as_deref(),
        Some("Your user set these steps' owners: Build the cap is You. Keep them so in plan.md.")
    );

    an_open_pr(&world.conn);
    let said = world.give(&mocks, T0 + 120).unwrap();
    assert_eq!(said, "PRJ-7: Build the cap · Agent");
    assert_eq!(world.steps().list[0].by, By::Agent);
    assert_eq!(Claims::own_task(&world.conn, KEY), None);
    assert_eq!(world.steps().told(), None);
}

#[test]
fn a_press_hands_over_a_step_the_new_plan_already_gives_you() {
    let mut world = World::new("give-kept", MIXED);
    let mocks = RunParts::new();
    world.give(&mocks, T0 + 60).unwrap();
    world.plan("## Steps\n\n- You: Build the cap\n- You: Check the cap on staging\n");
    an_open_pr(&world.conn);

    let said = world.give(&mocks, T0 + 120).unwrap();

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
    let mocks = RunParts::new();
    let run = mocks.run(&world.dir, None);
    let claims = run.claims();
    claims
        .own(&world.reg, &mut world.conn, KEY, BY, WHY, T0 + 60)
        .unwrap();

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
    let mocks = RunParts::new();
    let run = mocks.run(&world.dir, None);
    let claims = run.claims();
    claims
        .own(&world.reg, &mut world.conn, KEY, BY, WHY, T0 + 60)
        .unwrap();
    Steps::tick(&world.conn, KEY, "Sign the form", true).unwrap();
    Steps::press_done(&world.dir, &world.conn, KEY).unwrap();
    assert!(Steps::pressed(&world.conn, KEY));

    world.plan("- You: Sign the form\n- You: Call the bank\n");
    Steps::undone(&world.conn, KEY).unwrap();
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

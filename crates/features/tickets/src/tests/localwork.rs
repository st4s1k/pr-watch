use super::*;
use crate::flow::TABLE;
use crate::prs::TicketPrs;
use crate::ticketrun::TicketRun;
use crate::words::Words;
use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_store::door::Call;
use prw_store::registry::Registry;
use prw_store::store;
use serde_json::json;
use std::cell::RefCell;

const KEY: &str = "PRJ-1";
const BUILD: &str = "session:PRJ-1-build";

struct World {
    path: std::path::PathBuf,
    dir: StateDir,
    conn: Db,
    reg: Registry,
}

impl World {
    fn at(name: &str, hand: Option<&str>, events: &[(&str, &str)]) -> World {
        let path = std::env::temp_dir().join(format!("prw-local-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let dir = StateDir::new(&path);
        std::fs::create_dir_all(dir.ticket_work(&KEY.parse().unwrap())).unwrap();
        if let Some(hand) = hand {
            std::fs::write(
                dir.ticket_work(&KEY.parse().unwrap()).join("plan.md"),
                format!("Repo: orders\nBy hand: {hand}\n"),
            )
            .unwrap();
        }
        let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<crate::step::Step>());
        for (event, by) in [
            ("plan", BUILD),
            ("written", BUILD),
            ("build_it", "you"),
            ("test", BUILD),
            ("pr_opened", BUILD),
            ("merged", "check"),
        ]
        .iter()
        .chain(events)
        {
            let call = Call {
                tbl: TABLE,
                key: KEY,
                event,
                by,
                version: None,
                why: Some(event),
                job_kind: None,
            };
            call.send(&mut conn, &reg, 1).unwrap();
        }
        World {
            path,
            dir,
            conn,
            reg,
        }
    }

    fn state(&self) -> String {
        Ticket::of(&self.conn, KEY).kept_state().unwrap().into()
    }

    fn say(&mut self, word: &str) -> Result<String, crate::Error> {
        let sessions = MockSessions::new();
        let programs = MockPrograms::new();
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        let run = TicketRun {
            state_dir: &self.dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        };
        Words {
            session: "PRJ-1-orders-build",
            key: KEY,
        }
        .step(&self.reg, &mut self.conn, &run, word, 2)
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[derive(Default)]
struct Mock {
    calls: RefCell<Vec<(String, String, Vec<String>)>>,
    refuse: RefCell<Option<String>>,
}

impl Mock {
    fn refusing(skill: &str) -> Self {
        Self {
            calls: RefCell::new(Vec::new()),
            refuse: RefCell::new(Some(skill.to_string())),
        }
    }
}

impl Launches for Mock {
    fn launch(
        &self,
        _work: &Work,
        _state_dir: &StateDir,
        row: &Value,
        hand: &str,
        merged: &[String],
    ) -> Result<String, WorkError> {
        let key = row["key"].as_str().unwrap_or("").to_string();
        self.calls
            .borrow_mut()
            .push((key, hand.to_string(), merged.to_vec()));
        if let Some(skill) = self.refuse.borrow().as_ref() {
            return Err(WorkError::Sessions(prw_sessions::Error::SkillMissing(
                skill.clone(),
            )));
        }
        Ok("started".into())
    }
}

fn rows() -> Vec<Value> {
    vec![json!({"key": KEY, "title": "Sign in", "mine": true})]
}

fn check(world: &mut World, mock: &Mock) -> Vec<String> {
    let rows = rows();
    let refs: Vec<&Value> = rows.iter().collect();
    LocalWork::start_all(&world.dir, &mut world.conn, &refs, mock)
}

#[test]
fn a_ticket_at_local_work_starts_one_session_and_the_next_check_none() {
    let mut world = World::at("once", Some("sign in as an admin"), &[("by_hand", "check")]);
    let mock = Mock::default();
    assert_eq!(check(&mut world, &mock), ["started"]);
    assert!(check(&mut world, &mock).is_empty(), "a second check");
    let started = mock.calls.borrow();
    assert_eq!(started.len(), 1);
    assert_eq!(started[0].0, KEY);
    assert_eq!(started[0].1, "sign in as an admin");
}

#[test]
fn a_ticket_not_at_local_work_starts_no_session() {
    let mut world = World::at("not-at", Some("sign in"), &[]);
    let mock = Mock::default();
    assert_eq!(check(&mut world, &mock), Vec::<String>::new());
    assert_eq!(mock.calls.borrow().len(), 0);
    assert_eq!(world.state(), "finishing");
}

#[test]
fn a_ticket_with_a_result_file_already_starts_no_session() {
    let mut world = World::at("file", Some("sign in"), &[("by_hand", "check")]);
    std::fs::write(
        LocalWork::file(&world.dir, KEY),
        r#"{"parts":[{"part":"sign in","result":"pass","why":""}]}"#,
    )
    .unwrap();
    let mock = Mock::default();
    assert_eq!(check(&mut world, &mock), Vec::<String>::new());
}

#[test]
fn done_with_a_part_by_hand_goes_to_local_work_and_claims_nothing() {
    let mut world = World::at("done-hand", Some("sign in"), &[]);
    let said = world.say("done").unwrap();
    assert!(said.contains("Local work session"), "{said}");
    assert_eq!(world.state(), "local");
    assert!(crate::claims::Claims::own_task(&world.conn, KEY).is_none());
}

#[test]
fn done_with_no_part_by_hand_goes_to_moving_in_jira() {
    let mut world = World::at("done-plain", None, &[]);
    world.say("done").unwrap();
    assert_eq!(world.state(), "moving_jira");
}

fn result(world: &World, parts: &[(&str, &str)]) {
    let parts: Vec<Value> = parts
        .iter()
        .map(|(part, result)| json!({"part": part, "result": result, "why": "seen"}))
        .collect();
    std::fs::write(
        LocalWork::file(&world.dir, KEY),
        json!({"parts": parts}).to_string(),
    )
    .unwrap();
}

#[test]
fn worked_with_every_part_passed_moves_the_ticket_on() {
    let mut world = World::at("worked-pass", Some("sign in"), &[("by_hand", "check")]);
    result(&world, &[("sign in", "pass"), ("claims", "pass")]);
    let said = world.say("worked").unwrap();
    assert_eq!(said, "PRJ-1: step worked");
    assert_eq!(world.state(), "moving_jira");
    assert!(crate::claims::Claims::own_task(&world.conn, KEY).is_none());
}

#[test]
fn worked_with_a_failed_part_names_it_and_keeps_the_ticket_at_local_work() {
    let mut world = World::at("worked-fail", Some("sign in"), &[("by_hand", "check")]);
    result(&world, &[("sign in", "pass"), ("claims", "fail")]);
    let said = world.say("worked").unwrap();
    assert_eq!(said, "PRJ-1: stays at Local work: claims failed");
    assert_eq!(world.state(), "local");
}

#[test]
fn worked_with_a_yours_part_moves_the_ticket_on() {
    let mut world = World::at("worked-yours", Some("sign in"), &[("by_hand", "check")]);
    result(&world, &[("sign in", "pass"), ("deploy", "yours")]);
    world.say("worked").unwrap();
    assert_eq!(world.state(), "moving_jira");
    assert!(crate::claims::Claims::own_task(&world.conn, KEY).is_some());
}

#[test]
fn worked_with_no_result_file_or_a_wrong_one_is_refused() {
    let mut world = World::at("worked-none", Some("sign in"), &[("by_hand", "check")]);
    let none = world.say("worked").unwrap_err().to_string();
    assert!(none.contains("write $WORK/local.json first"), "{none}");
    result(&world, &[("sign in", "maybe")]);
    let wrong = world.say("worked").unwrap_err().to_string();
    assert!(wrong.contains("use pass, fail or yours"), "{wrong}");
    assert_eq!(world.state(), "local");
}

#[test]
fn only_the_yours_parts_are_left_to_the_user() {
    let mut world = World::at(
        "yours",
        Some("sign in; walk staging"),
        &[("by_hand", "check")],
    );
    result(
        &world,
        &[
            ("sign in", "pass"),
            ("walk staging", "yours"),
            ("deploy", "yours"),
        ],
    );
    let local = LocalWork::of(&world.dir, KEY).unwrap();
    assert_eq!(local.yours().as_deref(), Some("walk staging; deploy"));
    assert!(local.failed().is_none());
    let prs = [Pr {
        repo: "orders".into(),
        number: prw_types::PrNumber::new(7),
        merged: true,
        closed: true,
    }];
    let left = crate::lefthand::LeftByHand {
        state_dir: &world.dir,
        key: KEY,
        prs: &prs,
    };
    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let claims = crate::claims::Claims {
        run: &crate::ticketrun::TicketRun {
            state_dir: &world.dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
    };
    left.keep(&claims, &world.reg, &mut world.conn, "Pending", 3);
    assert_eq!(
        crate::lefthand::LeftByHand::task(&world.conn, KEY, Some("moving_jira")).as_deref(),
        Some("Yours: walk staging; deploy. Then close PRJ-1 in Jira.")
    );
}

#[test]
fn a_passed_ticket_leaves_nothing_to_the_user() {
    let mut world = World::at("passed", Some("sign in"), &[("by_hand", "check")]);
    result(&world, &[("sign in", "pass")]);
    assert_eq!(LocalWork::of(&world.dir, KEY).unwrap().yours(), None);
    let left = crate::lefthand::LeftByHand {
        state_dir: &world.dir,
        key: KEY,
        prs: &[],
    };
    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let claims = crate::claims::Claims {
        run: &crate::ticketrun::TicketRun {
            state_dir: &world.dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
    };
    assert_eq!(
        left.keep(&claims, &world.reg, &mut world.conn, "Closed", 3),
        None
    );
}

fn card(world: &World) -> (String, String) {
    let plan = crate::plan::Plan::of(&world.dir, KEY);
    let said = crate::say::OwnerLine {
        state_dir: &world.dir,
        key: KEY,
        plan: &plan,
        prs: &TicketPrs::default(),
    }
    .of(&world.conn, None);
    let stage = crate::stage::Stage {
        conn: &world.conn,
        key: KEY,
        prs: &TicketPrs::default(),
    }
    .of(&world.dir, None, false, None)
    .unwrap();
    (
        said["say"].as_str().unwrap().to_string(),
        stage["text"].as_str().unwrap().to_string(),
    )
}

#[test]
fn the_card_at_local_work_says_a_session_works_and_names_no_task_for_the_user() {
    let world = World::at("card-working", Some("sign in"), &[("by_hand", "check")]);
    let (said, stage) = card(&world);
    assert_eq!(
        said,
        "its local work session does the part by hand on this Mac."
    );
    assert_eq!(stage, "Local work · working");
}

#[test]
fn the_card_at_local_work_names_a_failed_part_as_the_users_to_fix() {
    let world = World::at("card-fail", Some("sign in"), &[("by_hand", "check")]);
    result(&world, &[("sign in", "pass"), ("claims", "fail")]);
    let (said, stage) = card(&world);
    assert_eq!(
        said,
        "local work failed: claims. Fix it, then close PRJ-1 in Jira."
    );
    assert_eq!(stage, "Local work · failed: claims");
}

#[test]
fn the_card_after_local_work_shows_yours_only_for_a_yours_part() {
    let mut world = World::at("card-yours", Some("sign in"), &[("by_hand", "check")]);
    result(&world, &[("sign in", "pass"), ("deploy", "yours")]);
    world.say("worked").unwrap();
    let (said, stage) = card(&world);
    assert_eq!(said, "your own task · deploy.");
    assert_eq!(stage, "Your own task · deploy");

    let mut passed = World::at("card-passed", Some("sign in"), &[("by_hand", "check")]);
    result(&passed, &[("sign in", "pass")]);
    passed.say("worked").unwrap();
    let (said, stage) = card(&passed);
    assert!(!said.contains("your own task"), "{said}");
    assert!(!stage.contains("Your own task"), "{stage}");
}

#[test]
fn the_ticks_after_local_work_turn_done_on_and_its_press_clears_the_line() {
    let mut world = World::at("ticks", Some("sign in"), &[("by_hand", "check")]);
    std::fs::write(
        world.dir.ticket_work(&KEY.parse().unwrap()).join("plan.md"),
        "## Steps\n\n- Agent: Add refunds\n- You: sign in\n- You: deploy\n",
    )
    .unwrap();
    result(&world, &[("sign in", "pass"), ("deploy", "yours")]);
    world.say("worked").unwrap();
    let steps = crate::steps::Steps::of;

    crate::steps::Steps::tick(&world.conn, KEY, "sign in", true).unwrap();
    crate::steps::Steps::tick(&world.conn, KEY, "deploy", true).unwrap();
    assert_eq!(
        crate::lefthand::LeftByHand::left(&world.dir, &world.conn, KEY),
        None
    );
    let shown = steps(&world.dir, &world.conn, KEY).shown(&world.dir, &world.conn, KEY, &[]);
    assert_eq!(shown["done"], "on");

    crate::steps::Steps::press_done(&world.dir, &world.conn, KEY).unwrap();
    let (said, stage) = card(&world);
    assert_eq!(said, "its steps are done.");
    assert_eq!(stage, "Its steps are done");
}

#[test]
fn a_reopened_ticket_gets_a_second_local_work_session() {
    let mut world = World::at("again", Some("sign in"), &[("by_hand", "check")]);
    let mock = Mock::default();
    assert_eq!(check(&mut world, &mock), ["started"]);
    result(&world, &[("sign in", "pass")]);
    assert!(check(&mut world, &mock).is_empty(), "no second run yet");
    crate::reopen::Reopen {
        state_dir: &world.dir,
        key: KEY,
    }
    .restart(&mut world.conn)
    .unwrap();
    assert!(!LocalWork::file(&world.dir, KEY).exists(), "the old result");
    assert!(LocalWork::of(&world.dir, KEY).is_none());
    assert_eq!(check(&mut world, &mock), ["started"]);
    assert_eq!(mock.calls.borrow().len(), 2);
}

#[test]
fn a_skill_refusal_is_logged_once_and_waits_until_the_skill_folder_changes() {
    let mut world = World::at("skill-wait", Some("sign in"), &[("by_hand", "check")]);
    let mock = Mock::refusing("prw:prw-local-work");

    let first = check(&mut world, &mock);
    assert_eq!(first.len(), 1);
    assert!(first[0].contains("prw-local-work"), "{first:?}");
    assert!(check(&mut world, &mock).is_empty(), "second check");
    assert!(check(&mut world, &mock).is_empty(), "third check");
    assert_eq!(mock.calls.borrow().len(), 1);

    let (said, _) = card(&world);
    assert!(said.contains("prw-local-work"), "{said}");
    assert_eq!(said.matches("prw-local-work").count(), 1, "{said}");

    let skill = world.dir.session_skills().join("skills/prw-local-work");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-local-work\n---\n").unwrap();
    *mock.refuse.borrow_mut() = None;

    assert_eq!(check(&mut world, &mock), ["started"]);
    assert_eq!(mock.calls.borrow().len(), 2);

    let (said, _) = card(&world);
    assert_eq!(
        said,
        "its local work session does the part by hand on this Mac."
    );
}

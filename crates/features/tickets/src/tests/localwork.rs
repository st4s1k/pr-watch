use super::*;
use crate::flow::TABLE;
use crate::prs::TicketPrs;
use crate::ticketrun::TicketRun;
use crate::words::Words;
use prw_core::state::table_of;
use prw_core::ticketboard::signedout::SignedOut;
use prw_store::door::Call;
use prw_store::registry::Registry;
use prw_store::store;
use prw_store::testhelp::TestDb;
use serde_json::json;
use std::cell::RefCell;
use std::sync::Arc;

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
            Call {
                tbl: TABLE,
                key: KEY,
                event,
                by,
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(&mut conn, &reg, 1)
            .unwrap();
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

    fn with_run<R>(dir: &StateDir, use_run: impl FnOnce(&TicketRun<'_>) -> R) -> R {
        let parts = crate::runparts::RunParts::new();
        let run = parts.run(dir, None);
        use_run(&run)
    }

    fn say(&mut self, word: &str) -> Result<String, crate::Error> {
        let dir = self.dir.clone();
        Self::with_run(&dir, |run| {
            Words {
                session: "PRJ-1-orders-build",
                key: KEY,
            }
            .step(
                &self.reg,
                &mut self.conn,
                run,
                crate::StepSaid { word, words: None },
                Err(SignedOut::NothingSaved),
                2,
            )
        })
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[derive(Default)]
struct FakeLauncher {
    calls: RefCell<Vec<(String, String, Vec<String>)>>,
    refuse: RefCell<Option<String>>,
}

impl FakeLauncher {
    fn refusing(skill: &str) -> Self {
        Self {
            calls: RefCell::new(Vec::new()),
            refuse: RefCell::new(Some(skill.to_string())),
        }
    }
}

impl Launches for FakeLauncher {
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

fn check(world: &mut World, mock: &FakeLauncher) -> Vec<String> {
    let rows = [json!({"key": KEY, "title": "Sign in", "mine": true})];
    let refs: Vec<&Value> = rows.iter().collect();
    LocalWork::start_all(&world.dir, &mut world.conn, &refs, mock)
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

fn card(world: &World) -> (String, String) {
    let plan = crate::plan::Plan::of(&world.dir, KEY);
    let said = crate::say::OwnerLine {
        state_dir: &world.dir,
        key: KEY,
        plan: &plan,
        prs: &TicketPrs::default(),
    }
    .of(&world.conn, None, None);
    let stage = crate::stage::Stage {
        conn: &world.conn,
        key: KEY,
        prs: &TicketPrs::default(),
    }
    .of(&world.dir, None, None, false, None)
    .unwrap();
    (
        said["say"].as_str().unwrap().to_string(),
        stage["text"].as_str().unwrap().to_string(),
    )
}

#[test]
fn start_all_skips_when_not_at_local_step() {
    let mut world = World::at("not-at", Some("sign in"), &[]);
    keep::Keep::on(&world.conn)
        .note_put(NOTE, KEY, r#"{"skill":"prw:x","state":"old"}"#)
        .unwrap();
    let mock = FakeLauncher::default();
    assert_eq!(check(&mut world, &mock), Vec::<String>::new());
    assert_eq!(
        keep::Keep::on(&world.conn)
            .note_get(NOTE, KEY)
            .unwrap()
            .as_deref(),
        Some(r#"{"skill":"prw:x","state":"old"}"#)
    );
}

#[test]
fn start_all_waits_for_missing_skill_then_starts_once_and_reopens() {
    let mut world = World::at("skill-wait", Some("sign in"), &[("by_hand", "check")]);
    let mock = FakeLauncher::refusing("prw:prw-local-work");
    assert!(check(&mut world, &mock)[0].contains("prw-local-work"));
    assert_eq!(check(&mut world, &mock), Vec::<String>::new());
    let (said, _) = card(&world);
    assert_eq!(said.matches("prw-local-work").count(), 1, "{said}");
    let skill = world.dir.session_skills().join("skills/prw-local-work");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-local-work\n---\n").unwrap();
    *mock.refuse.borrow_mut() = None;
    assert_eq!(check(&mut world, &mock), ["started"]);
    assert_eq!(check(&mut world, &mock), Vec::<String>::new());
    result(&world, &[("sign in", "pass")]);
    crate::reopen::Reopen {
        state_dir: &world.dir,
        key: KEY,
    }
    .restart(&mut world.conn)
    .unwrap();
    assert_eq!(check(&mut world, &mock), ["started"]);
}

#[test]
fn done_worked_left_by_hand_and_card_wire_local_work_state() {
    let mut world = World::at("done-hand", Some("sign in"), &[]);
    assert!(world.say("done").unwrap().contains("Local work session"));
    assert_eq!(world.state(), "local");
    assert!(world
        .say("worked")
        .unwrap_err()
        .to_string()
        .contains("local.json"));

    result(&world, &[("sign in", "pass"), ("claims", "fail")]);
    assert!(world.say("worked").unwrap().contains("claims failed"));
    assert_eq!(card(&world).1, "Local work · failed: claims");
}

#[test]
fn done_without_hand_part_goes_straight_to_moving_jira() {
    let mut world = World::at("done-plain", None, &[]);
    world.say("done").unwrap();
    assert_eq!(world.state(), "moving_jira");
}

#[test]
fn left_by_hand_and_ticks_update_card_through_completion() {
    let mut world = World::at("yours", Some("sign in; deploy"), &[("by_hand", "check")]);
    std::fs::write(
        world.dir.ticket_work(&KEY.parse().unwrap()).join("plan.md"),
        "## Steps\n\n- Agent: Add refunds\n- You: sign in\n- You: deploy\n",
    )
    .unwrap();
    result(&world, &[("sign in", "pass"), ("deploy", "yours")]);
    world.say("worked").unwrap();
    assert_eq!(world.state(), "moving_jira");
    assert_eq!(card(&world).1, "Your own task · deploy");

    let prs = [Pr {
        repo: "orders".into(),
        number: prw_types::PrNumber::new(7),
        merged: true,
        closed: true,
        state_since: None,
    }];
    let left = crate::lefthand::LeftByHand {
        state_dir: &world.dir,
        key: KEY,
        prs: &prs,
    };
    let dir = world.dir.clone();
    World::with_run(&dir, |run| {
        let claims = crate::claims::Claims { run };
        left.keep(&claims, &world.reg, &mut world.conn, "Pending", 3);
    });
    assert_eq!(
        crate::lefthand::LeftByHand::task(&world.conn, KEY, Some("moving_jira")).as_deref(),
        Some("Yours: deploy. Then close PRJ-1 in Jira.")
    );
    crate::steps::Steps::tick(&world.conn, KEY, "sign in", true).unwrap();
    crate::steps::Steps::tick(&world.conn, KEY, "deploy", true).unwrap();
    crate::steps::Steps::press_done(&world.dir, &world.conn, KEY).unwrap();
    assert_eq!(card(&world).1, "Its steps are done");
}

#[test]
fn late_done_at_over_moves_when_merged_and_refuses_without_parking_when_not() {
    let merged_picture = serde_json::to_string(&prw_pr::picture::Picture {
        mine: true,
        ticket: KEY.parse().ok(),
        merged: true,
        closed: true,
        ..prw_pr::picture::Picture::default()
    })
    .unwrap();

    let mut merged = World::at("late-merged", None, &[("late", "check")]);
    keep::Keep::on(&merged.conn)
        .put_picture(prw_pr::engine::PR, "orders#9", 1, &merged_picture)
        .unwrap();
    merged.say("done").unwrap();
    assert_eq!(merged.state(), "moving_jira");
    assert!(!Ticket::of(&merged.conn, KEY).is_parked());

    let mut unmerged = World::at("late-unmerged", None, &[("late", "check")]);
    assert!(unmerged.say("done").is_err());
    assert_eq!(unmerged.state(), "over");
    assert!(!Ticket::of(&unmerged.conn, KEY).is_parked());

    let mut hand = World::at("late-hand", Some("sign in"), &[("late", "check")]);
    keep::Keep::on(&hand.conn)
        .put_picture(prw_pr::engine::PR, "orders#9", 1, &merged_picture)
        .unwrap();
    hand.say("done").unwrap();
    assert_eq!(hand.state(), "moving_jira");
    assert!(!Ticket::of(&hand.conn, KEY).is_parked());
}

#[test]
fn a_no_code_subtask_with_a_yours_part_is_not_delivered_until_steps_are_pressed() {
    let path = std::env::temp_dir().join(format!("prw-local-yours-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let dir = StateDir::new(&path);
    let work = dir.ticket_work(&"ABC-13".parse().unwrap());
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(work.join("plan.md"), "## Steps\n\n- You: Sign the form\n").unwrap();
    std::fs::write(
        work.join("local.json"),
        json!({"parts": [{"part": "Sign the form", "result": "yours", "why": "seen"}]}).to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    for (event, by) in [
        ("plan", "session:ABC-13-plan"),
        ("by_hand", "session:ABC-13-plan"),
        ("worked", "session:ABC-13-local"),
    ] {
        Call {
            tbl: TABLE,
            key: "ABC-13",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1)
        .unwrap();
    }
    let rows = vec![
        json!({"key": "ABC-12", "title": "Story", "status": "In Progress", "category": "indeterminate", "mine": true}),
        json!({"key": "ABC-13", "title": "Sub 1", "status": "In Progress", "category": "indeterminate", "mine": true, "subtask": true, "parent": {"key": "ABC-12"}}),
        json!({"key": "ABC-14", "title": "Sub 2", "status": "In Progress", "category": "indeterminate", "mine": true, "subtask": true, "parent": {"key": "ABC-12"}}),
    ];
    crate::read::Read::keep(&mut conn, Arc::new(json!({"rows": rows})));
    let parts = crate::runparts::RunParts::new();
    let run = parts.run(&dir, None);
    crate::claims::Claims { run: &run }
        .own(&reg, &mut conn, "ABC-13", "local", "Sign the form", 2)
        .unwrap();

    let refs: Vec<&Value> = rows.iter().collect();
    let prs = std::collections::HashMap::new();
    let delivered = LocalWork::delivered(&dir, &conn, &refs);
    assert!(!delivered.contains("ABC-13"));
    let story = crate::points::Story::of(&refs, "ABC-12", &prs).with_delivered(&delivered);
    assert_eq!(story.open(), Some("ABC-13"));
    assert!(!story.ended());

    Call {
        tbl: TABLE,
        key: "ABC-13",
        event: "in_jira",
        by: "check",
        version: None,
        why: Some("moved"),
        job_kind: None,
    }
    .send(&mut conn, &reg, 3)
    .unwrap();
    assert!(!LocalWork::delivered(&dir, &conn, &refs).contains("ABC-13"));

    crate::steps::Steps::tick(&conn, "ABC-13", "Sign the form", true).unwrap();
    crate::steps::Steps::press_done(&dir, &conn, "ABC-13").unwrap();
    let delivered = LocalWork::delivered(&dir, &conn, &refs);
    assert!(delivered.contains("ABC-13"));
    let story = crate::points::Story::of(&refs, "ABC-12", &prs).with_delivered(&delivered);
    assert_eq!(story.open(), Some("ABC-14"));

    let done_rows = [
        rows[0].clone(),
        rows[1].clone(),
        json!({"key": "ABC-14", "title": "Sub 2", "status": "Closed", "category": "done", "mine": true, "subtask": true, "parent": {"key": "ABC-12"}}),
    ];
    let done_refs: Vec<&Value> = done_rows.iter().collect();
    let delivered = LocalWork::delivered(&dir, &conn, &done_refs);
    let story = crate::points::Story::of(&done_refs, "ABC-12", &prs).with_delivered(&delivered);
    assert_eq!(story.open(), None);
    assert!(story.ended());

    drop(conn);
    let _ = std::fs::remove_dir_all(&path);
}

#[test]
fn the_local_work_starts_with_its_merged_prs_once_the_pull_requests_can_be_read() {
    let mut world = World::at("prs-unread", Some("sign in"), &[("by_hand", "check")]);
    let merged = prw_pr::picture::Picture {
        mine: true,
        ticket: KEY.parse().ok(),
        merged: true,
        closed: true,
        ..prw_pr::picture::Picture::default()
    };
    keep::Keep::on(&world.conn)
        .put_picture(
            prw_pr::engine::PR,
            "orders#9",
            1,
            &serde_json::to_string(&merged).unwrap(),
        )
        .unwrap();
    let mock = FakeLauncher::default();
    let db = world.dir.db();

    TestDb::rename_table(&db, "pictures", "pictures_gone").unwrap();
    let (lines, logged) = log::captured(|| check(&mut world, &mock));
    assert_eq!(lines, Vec::<String>::new());
    assert!(mock.calls.borrow().is_empty());
    assert_eq!(
        logged,
        ["starting the work after the merge waits: the pull requests cannot be read: pr-watch.db: no such table: pictures"]
    );

    TestDb::rename_table(&db, "pictures_gone", "pictures").unwrap();
    assert_eq!(check(&mut world, &mock), ["started"]);
    assert_eq!(mock.calls.borrow()[0].2, ["orders#9"]);
}

#[test]
fn fallback_ticket_keys_stay_inside_tickets_dir() {
    let dir = StateDir::new(prw_types::fresh_dir("prw-localwork-contain"));
    let tickets = dir.tickets();
    for bad in ["..", ".", "../../etc/passwd", "/abs", "a/b", "a\\b", ""] {
        let file = LocalWork::file(&dir, bad);
        let parent = file.parent().unwrap();
        assert_eq!(parent.parent(), Some(tickets.as_path()), "{bad}: {file:?}");
        assert!(
            !parent
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir)),
            "{bad}: {file:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&*dir);
}

use super::*;
use crate::flow::TABLE;
use crate::words::Words;
use prw_core::door::Call;
use prw_core::state::table_of;
use prw_core::store;
use prw_core::table::Registry;
use serde_json::json;
use std::cell::RefCell;

const KEY: &str = "PRJ-1";
const BUILD: &str = "session:PRJ-1-build";

struct World {
    path: std::path::PathBuf,
    dir: StateDir,
    conn: Connection,
    reg: Registry,
}

impl World {
    fn at(name: &str, hand: Option<&str>, events: &[(&str, &str)]) -> World {
        let path = std::env::temp_dir().join(format!("prw-local-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let dir = StateDir::new(&path);
        std::fs::create_dir_all(dir.ticket_work(KEY)).unwrap();
        if let Some(hand) = hand {
            std::fs::write(
                dir.ticket_work(KEY).join("plan.md"),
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
        Words {
            session: "PRJ-1-orders-build",
            key: KEY,
        }
        .step(&self.reg, &self.dir, &mut self.conn, word, 2)
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[derive(Default)]
struct Mock(RefCell<Vec<(String, String, Vec<String>)>>);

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
        self.0
            .borrow_mut()
            .push((key, hand.to_string(), merged.to_vec()));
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
    let started = mock.0.borrow();
    assert_eq!(started.len(), 1);
    assert_eq!(started[0].0, KEY);
    assert_eq!(started[0].1, "sign in as an admin");
}

#[test]
fn a_ticket_not_at_local_work_starts_no_session() {
    let mut world = World::at("not-at", Some("sign in"), &[]);
    let mock = Mock::default();
    assert!(check(&mut world, &mock).is_empty());
    assert!(mock.0.borrow().is_empty());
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
    assert!(check(&mut world, &mock).is_empty());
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

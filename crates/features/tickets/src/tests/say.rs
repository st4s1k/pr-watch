use super::*;
use prw_core::table::Who;
use prw_store::door::ParkedLine;
use prw_store::registry::Registry;
use prw_store::store::{self, params};

use crate::event::StepEvent;
use crate::flow::TABLE;

const KEY: &str = "PRJ-1";

struct Said {
    line: Value,
    takes_stop: bool,
}

impl Said {
    fn parked_at(step: Step) -> Said {
        let id = step.def().id;
        let path = prw_types::fresh_dir(&format!("prw-say-parked-{id}"));
        let state_dir = StateDir::new(path.clone());
        let mut conn = store::open(&state_dir.db()).unwrap();
        conn.write(|tx| {
            tx.exec(
                "INSERT INTO states (tbl, key, state, version, since, \"by\", why) VALUES (?1, ?2, ?3, 1, 1, 'app', '')",
                params![TABLE, KEY, id],
            )
        })
        .unwrap();
        ParkedLine {
            tbl: TABLE,
            key: KEY,
            line: "the watch looked at it",
        }
        .park(&mut conn)
        .unwrap();
        let mut reg = Registry::default();
        reg.add(crate::step::table());
        let line = OwnerLine {
            state_dir: &state_dir,
            key: KEY,
            plan: &Plan::of(&state_dir, KEY),
            prs: &TicketPrs::default(),
        }
        .of(&conn, None);
        let takes_stop = Ticket::of(&conn, KEY).takes(&reg, StepEvent::Stop, Who::You);
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
        Said { line, takes_stop }
    }

    fn words(&self) -> &str {
        self.line["say"].as_str().unwrap()
    }
}

#[test]
fn a_parked_step_names_stop_exactly_when_it_takes_one_from_you() {
    for &step in Step::ALL {
        let said = Said::parked_at(step);
        assert_eq!(
            said.words().contains("Stop"),
            said.takes_stop,
            "{step:?}: {}",
            said.words()
        );
        if said.takes_stop {
            assert_eq!(said.words(), "parked. Stop clears it.", "{step:?}");
        }
    }
}

#[test]
fn parked_local_work_is_yours_to_do_by_hand_and_close_in_jira() {
    let said = Said::parked_at(Step::Local);
    assert_eq!(
        said.words(),
        "parked. Do the part by hand, then close PRJ-1 in Jira."
    );
    assert_eq!(said.line["owner"], YOU);
}

#[test]
fn a_parked_finishing_ticket_is_yours_to_finish_too() {
    assert_eq!(
        Said::parked_at(Step::Finishing).words(),
        "parked. Do the part by hand, then close PRJ-1 in Jira."
    );
}

#[test]
fn a_parked_step_no_session_works_on_says_what_its_step_waits_for() {
    assert_eq!(Said::parked_at(Step::Pr).words(), "it opens the PR.");
    assert_eq!(
        Said::parked_at(Step::Waits).words(),
        "it waits for a subtask to finish."
    );
}

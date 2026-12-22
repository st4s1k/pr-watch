use std::path::PathBuf;

use prw_core::jira::ticket::{Person, Ticket as JiraTicket, TicketStatus};
use prw_core::jira::Fail;
use prw_core::state::table_of;
use prw_core::ticketboard::{BatchItem, MockTicketBoard};
use prw_store::door::Call;
use prw_store::store;
use prw_types::fresh_dir;
use prw_types::statedir::StateDir;

use super::*;
use crate::check::tests::mock_board;
use crate::flow::Flow;
use crate::listing::Listing;
use crate::runparts::RunParts;
use crate::ticket::Ticket;

const KEY: &str = "PRJ-31";
const NOW: i64 = 1_000_000;
const BUILDING: [&str; 3] = ["plan", "written", "build_it"];
const LEFT: &str = "PRJ-31: build → not_yours: it is not yours in Jira any more";

#[derive(Clone, Copy)]
pub(crate) enum Jira {
    Yours,
    Teammates,
    InTesting,
    DoneByTeammate,
    Deleted,
    Down,
}

impl Jira {
    fn answer(self, key: &TicketKey) -> BatchItem<JiraTicket> {
        let (who, status, category) = match self {
            Self::Yours => ("me", "In Progress", "indeterminate"),
            Self::Teammates => ("other", "In Progress", "indeterminate"),
            Self::InTesting => ("other", "In QA", "indeterminate"),
            Self::DoneByTeammate => ("other", "Closed", "done"),
            Self::Deleted => {
                return BatchItem {
                    key: key.clone(),
                    result: Ok(None),
                }
            }
            Self::Down => {
                let down = Fail::Failed {
                    status: None,
                    line: "no route to Jira".into(),
                };
                return BatchItem::of(key, Err(down));
            }
        };
        let ticket = JiraTicket {
            assignee: Some(Person {
                account_id: who.parse().ok(),
                ..Person::default()
            }),
            status: TicketStatus {
                name: status.into(),
                category: category.into(),
            },
            ..JiraTicket::stub(key.clone())
        };
        BatchItem::of(key, Ok(ticket))
    }

    pub(crate) fn asked_once_for(self, count: usize) -> MockTicketBoard {
        let mut board = mock_board();
        board
            .expect_read_tickets()
            .times(1)
            .withf(move |keys, scope| keys.len() == count && *scope == TicketScope::Check)
            .returning(move |keys, _| keys.iter().map(|key| self.answer(key)).collect());
        board
    }
}

fn never_asked() -> MockTicketBoard {
    let mut board = mock_board();
    board.expect_read_tickets().times(0);
    board.expect_read_ticket().times(0);
    board
}

struct World {
    path: PathBuf,
    state_dir: StateDir,
    conn: Db,
    reg: Registry,
}

impl World {
    fn new(name: &str) -> Self {
        let path = fresh_dir(&format!("prw-gone-{name}"));
        let state_dir = StateDir::new(path.clone());
        std::fs::write(state_dir.config(), json!({"me": "me"}).to_string()).unwrap();
        let conn = store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<Step>());
        Self {
            path,
            state_dir,
            conn,
            reg,
        }
    }

    fn building(name: &str) -> Self {
        let mut world = Self::new(name);
        world.go(KEY, &BUILDING);
        world
    }

    fn go(&mut self, key: &str, events: &[&str]) {
        for event in events {
            Call {
                tbl: TABLE,
                key,
                event,
                by: match *event {
                    "build_it" | "claimed" | "stop" => "you",
                    "all_merged" => "check",
                    _ => "session:S-build",
                },
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(&mut self.conn, &self.reg, NOW)
            .unwrap();
        }
    }

    fn check(&mut self, board: &MockTicketBoard, mine: &[&str]) -> Vec<String> {
        self.check_as("me", board, mine)
    }

    fn check_as(&mut self, me: &str, board: &MockTicketBoard, mine: &[&str]) -> Vec<String> {
        let rows: Vec<Value> = mine
            .iter()
            .map(|key| {
                json!({"key": key, "title": "t", "mine": true, "components": [],
                    "status": "In Progress", "category": "indeterminate"})
            })
            .collect();
        let parts = RunParts::new();
        Flow {
            run: &parts.run(&self.state_dir, Some(board)),
            reg: &self.reg,
            now: NOW + 10,
        }
        .follow_on(
            &mut self.conn,
            &json!({"meId": me, "rows": rows}),
            &prw_pr::pictureshelf::PictureShelf::new(),
            &[],
            &Listing::Read {
                named: std::collections::BTreeMap::new(),
                failed: Vec::new(),
            },
        )
    }

    fn step(&self, key: &str) -> Option<Step> {
        Ticket::of(&self.conn, key).step()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[test]
fn a_ticket_given_to_a_teammate_goes_to_not_yours_at_the_second_check_and_back_to_plan() {
    let mut world = World::building("teammate");

    let first = world.check(&Jira::Teammates.asked_once_for(1), &[]);
    assert_eq!(first, Vec::<String>::new());
    assert_eq!(world.step(KEY), Some(Step::Build));

    let second = world.check(&Jira::Teammates.asked_once_for(1), &[]);
    assert_eq!(second, [LEFT]);
    assert_eq!(world.step(KEY), Some(Step::NotYours));

    let back = world.check(&never_asked(), &[KEY]);
    assert_eq!(world.step(KEY), Some(Step::Plan), "{back:?}");
}

#[test]
fn a_ticket_jira_does_not_say_is_a_teammates_stays_where_it_is() {
    for (name, says) in [
        ("yours", [Jira::Yours; 3]),
        ("testing", [Jira::InTesting; 3]),
        ("deleted", [Jira::Teammates, Jira::Deleted, Jira::Deleted]),
        ("down", [Jira::Teammates, Jira::Down, Jira::Down]),
        (
            "yours-between",
            [Jira::Teammates, Jira::Yours, Jira::Teammates],
        ),
    ] {
        let mut world = World::building(name);
        for jira in says {
            let lines = world.check(&jira.asked_once_for(1), &[]);
            assert_eq!(lines, Vec::<String>::new(), "{name}");
            assert_eq!(world.step(KEY), Some(Step::Build), "{name}");
        }
    }
}

#[test]
fn a_ticket_done_in_jira_goes_to_done() {
    let mut world = World::building("done");
    world.check(&Jira::DoneByTeammate.asked_once_for(1), &[]);
    assert_eq!(world.step(KEY), Some(Step::Done));
}

#[test]
fn jira_is_not_asked_for_a_ticket_with_a_row_or_one_nobody_works_on() {
    let mut world = World::building("not-asked");
    world.go("PRJ-32", &["plan", "claimed"]);
    world.go("PRJ-33", &["plan", "all_merged"]);
    world.go("PRJ-34", &["plan", "stop"]);
    world.go("PRJ-35@orders", &["plan"]);

    world.check(&never_asked(), &[KEY]);

    assert_eq!(world.step(KEY), Some(Step::Build));
}

#[test]
fn jira_is_not_asked_when_the_read_does_not_say_who_you_are() {
    let mut world = World::building("no-id");
    world.check_as("", &never_asked(), &[]);
    assert_eq!(world.step(KEY), Some(Step::Build));
}

#[test]
fn one_check_asks_for_ten_tickets_at_most() {
    let mut world = World::new("twelve");
    for number in 41..53 {
        world.go(&format!("PRJ-{number}"), &BUILDING);
    }
    world.check(&Jira::Yours.asked_once_for(10), &[]);
}

#[test]
fn steps_that_cannot_be_read_are_said_and_move_nothing() {
    use prw_store::testhelp::TestDb;
    let mut world = World::building("unread");
    let db = world.state_dir.db();
    TestDb::rename_table(&db, "states", "states_gone").unwrap();
    let lines = world.check(&never_asked(), &[]);
    TestDb::rename_table(&db, "states_gone", "states").unwrap();
    assert_eq!(
        lines,
        ["the steps cannot be read: no ticket that left My tickets moves in this check (pr-watch.db: no such table: states)"]
    );
}

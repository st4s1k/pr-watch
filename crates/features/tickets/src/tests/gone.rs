use std::path::PathBuf;

use mockall::predicate::eq;
use prw_core::jira::ticket::{Person, Ticket as JiraTicket, TicketStatus};
use prw_core::jira::Fail;
use prw_core::session::Kind;
use prw_core::state::table_of;
use prw_core::ticketboard::{BatchItem, MockTicketBoard};
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_sessions::record::Record;
use prw_store::door::Call;
use prw_store::keep::Keep;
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
const SESSION: &str = "PRJ-31-orders-build";
const GO_ON: &str = "Go on: the ticket is yours to work on again. Its PR #287 is open.";
const GO_ON_WITH_THE_PLAN: &str = "Go on with the plan: the ticket is yours to work on again.";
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

fn row(key: &str, mine: bool) -> Value {
    json!({"key": key, "title": "t", "mine": mine, "components": [],
        "status": "In Progress", "category": "indeterminate"})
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
        self.check_beside(&RunParts::new(), me, board, mine)
    }

    fn check_beside(
        &mut self,
        parts: &RunParts,
        me: &str,
        board: &MockTicketBoard,
        mine: &[&str],
    ) -> Vec<String> {
        let rows: Vec<Value> = mine.iter().map(|key| row(key, true)).collect();
        self.check_rows(parts, me, board, &rows)
    }

    fn check_rows(
        &mut self,
        parts: &RunParts,
        me: &str,
        board: &MockTicketBoard,
        rows: &[Value],
    ) -> Vec<String> {
        let live = Record::live(&self.conn).unwrap();
        Flow {
            run: &parts.run(&self.state_dir, Some(board)),
            reg: &self.reg,
            now: NOW + 10,
        }
        .follow_on(
            &mut self.conn,
            &json!({"meId": me, "rows": rows}),
            &prw_pr::pictureshelf::PictureShelf::new(),
            &live,
            &Listing::Read {
                named: std::collections::BTreeMap::new(),
                failed: Vec::new(),
            },
        )
    }

    fn taken_with_an_open_pr(name: &str) -> Self {
        let mut world = Self::building(name);
        let picture = Picture {
            mine: true,
            ticket: KEY.parse().ok(),
            ..Picture::default()
        };
        Keep::on(&world.conn)
            .put_picture(
                PR,
                "orders#287",
                NOW,
                &serde_json::to_string(&picture).unwrap(),
            )
            .unwrap();
        world.check(&never_asked(), &[KEY]);
        assert_eq!(world.step(KEY), Some(Step::Pr));
        world.taken();
        world
    }

    fn taken(&mut self) {
        for _ in 0..2 {
            self.at_the_teammate();
        }
        assert_eq!(self.step(KEY), Some(Step::NotYours));
    }

    fn at_the_teammate(&mut self) -> Vec<String> {
        self.check(&Jira::Teammates.asked_once_for(1), &[])
    }

    fn back_at_an_approval(name: &str) -> Self {
        let mut world = Self::taken_with_an_open_pr(name);
        world.session("waits_for_approval");
        world.back(0);
        assert_eq!(world.step(KEY), Some(Step::Pr));
        world
    }

    fn session(&mut self, state: &str) {
        let id: prw_types::SessionId = SESSION.parse().unwrap();
        let record = Record {
            kind: Kind::Build,
            key: prw_sessions::SessionKey::parse(KEY),
            host: Some(id.clone()),
            ..Record::new(id)
        };
        Record::claim(&mut self.conn, &record, false).unwrap();
        self.session_is(state);
    }

    fn session_is(&self, state: &str) {
        self.conn
            .write(|tx| tx.exec("UPDATE sessions SET state = ?1", store::params![state]))
            .unwrap();
    }

    fn back(&mut self, sends: usize) -> Vec<String> {
        self.back_with(GO_ON, sends)
    }

    fn back_with(&mut self, words: &'static str, sends: usize) -> Vec<String> {
        let parts = RunParts::with_sessions(|sessions| {
            sessions.expect_start().times(0);
            sessions
                .expect_send()
                .times(sends)
                .with(
                    eq(SESSION.parse::<prw_types::SessionId>().unwrap()),
                    eq(words),
                )
                .returning(|_, _| Ok(()));
        });
        self.check_beside(&parts, "me", &never_asked(), &[KEY])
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

#[test]
fn a_session_told_stop_goes_on_once_when_its_ticket_comes_back_with_an_open_pr() {
    let mut world = World::taken_with_an_open_pr("pr-back");
    world.session("idle");

    let back = world.back(1);
    assert_eq!(world.step(KEY), Some(Step::Pr), "{back:?}");
    assert!(
        back.contains(&format!("{KEY}: yours again: session {SESSION} told")),
        "{back:?}"
    );

    for _ in 0..2 {
        world.back(0);
        assert_eq!(world.step(KEY), Some(Step::Pr));
    }
}

#[test]
fn the_words_wait_for_a_session_at_an_approval_and_the_ticket_moves() {
    let mut world = World::taken_with_an_open_pr("pr-approval");
    world.session("waits_for_approval");

    let back = world.back(0);
    assert_eq!(world.step(KEY), Some(Step::Pr), "{back:?}");
    assert!(
        back.contains(&format!(
            "{KEY}: yours again: session {SESSION} waits for your approval in its window, told after"
        )),
        "{back:?}"
    );

    world.session_is("idle");
    world.back(1);
    world.back(0);
}

#[test]
fn a_session_that_ends_before_it_heard_the_words_leaves_none_for_the_next_one() {
    let mut world = World::taken_with_an_open_pr("pr-ended");
    world.session("waits_for_approval");
    world.back(0);

    world.session_is("ended");
    world.back(0);
    world.session_is("idle");
    world.back(0);
}

#[test]
fn a_ticket_that_comes_back_with_an_open_pr_and_no_session_starts_none() {
    let mut world = World::taken_with_an_open_pr("pr-alone");
    let back = world.back(0);
    assert_eq!(world.step(KEY), Some(Step::Pr), "{back:?}");
}

#[test]
fn a_session_is_not_told_to_go_on_with_a_ticket_that_went_back_to_a_teammate() {
    let mut world = World::back_at_an_approval("pr-teammate-again");
    world.session_is("idle");

    assert_eq!(world.at_the_teammate(), Vec::<String>::new());
    assert_eq!(world.step(KEY), Some(Step::Pr));
    assert_eq!(
        world.at_the_teammate(),
        ["PRJ-31: pr → not_yours: it is not yours in Jira any more"]
    );
    assert_eq!(world.step(KEY), Some(Step::NotYours));

    world.back(1);
    assert_eq!(world.step(KEY), Some(Step::Pr));
    world.back(0);
}

#[test]
fn one_odd_read_without_the_ticket_keeps_the_words_for_the_next_check() {
    let mut world = World::back_at_an_approval("pr-odd-read");

    world.at_the_teammate();
    assert_eq!(world.step(KEY), Some(Step::Pr));

    world.session_is("idle");
    world.back(1);
    world.back(0);
}

#[test]
fn a_session_is_not_told_to_go_on_with_the_plan_of_a_ticket_that_went_back_to_a_teammate() {
    let mut world = World::building("plan-teammate-again");
    world.taken();
    world.session("waits_for_approval");
    world.back_with(GO_ON_WITH_THE_PLAN, 0);
    assert_eq!(world.step(KEY), Some(Step::Plan));
    world.session_is("idle");

    assert_eq!(world.at_the_teammate(), Vec::<String>::new());
    assert_eq!(world.step(KEY), Some(Step::Plan));
    world.at_the_teammate();
    assert_eq!(world.step(KEY), Some(Step::NotYours));

    world.back_with(GO_ON_WITH_THE_PLAN, 1);
    assert_eq!(world.step(KEY), Some(Step::Plan));
    world.back_with(GO_ON_WITH_THE_PLAN, 0);
}

#[test]
fn a_session_is_not_told_to_go_on_with_a_ticket_listed_as_a_teammates() {
    let mut world = World::back_at_an_approval("pr-listed-teammates");
    world.session_is("idle");

    let lines = world.check_rows(&RunParts::new(), "me", &never_asked(), &[row(KEY, false)]);

    assert_eq!(lines, Vec::<String>::new());
    assert_eq!(world.step(KEY), Some(Step::Pr));
}

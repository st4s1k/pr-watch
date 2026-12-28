use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use proptest::prelude::*;
use proptest::sample::select;
use proptest_state_machine::{prop_state_machine, ReferenceStateMachine, StateMachineTest};
use prw_core::jira::metadata::Transition;
use prw_core::jira::ticket::Ticket as BoardTicket;
use prw_core::jira::Fail;
use prw_core::state::State;
use prw_core::table::{Owner, Who};
use prw_core::ticketboard::{MockTicketBoard, TicketBoard};
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_store::door::{KeyState, Moved, LEFT_BY_HAND};
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::{self, Db};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::event::StepEvent;
use crate::flow::TABLE;
use crate::lefthand::LeftByHand;
use crate::moves::Moves;
use crate::prs::TicketPrs;
use crate::stage::Stage;
use crate::step::{self, Step};
use crate::ticket::Ticket;
use prw_types::fresh_dir;

const NOW: i64 = 1_762_074_000;
const HAND_TEXT: &str = "walk the staging flow";
const HAND_STATUS: &str = "Pending";
const KEY: &str = "PRJ-2";

static RUN: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sender {
    You,
    App,
    Check,
    Session,
}

impl Sender {
    const ALL: [Self; 4] = [Self::You, Self::App, Self::Check, Self::Session];

    fn who(self) -> Who<'static> {
        match self {
            Self::You => Who::You,
            Self::App => Who::App,
            Self::Check => Who::Check,
            Self::Session => Who::Session("proof"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum JiraStatus {
    ToDo,
    InProgress,
    Pending,
    InReview,
    ReadyToTest,
    Closed,
}

impl JiraStatus {
    const ALL: [Self; 6] = [
        Self::ToDo,
        Self::InProgress,
        Self::Pending,
        Self::InReview,
        Self::ReadyToTest,
        Self::Closed,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::ToDo => "To Do",
            Self::InProgress => "In Progress",
            Self::Pending => "Pending",
            Self::InReview => "In Review",
            Self::ReadyToTest => "Ready to Test",
            Self::Closed => "Closed",
        }
    }

    fn category(self) -> &'static str {
        match self {
            Self::ToDo => "new",
            Self::InProgress | Self::Pending | Self::InReview | Self::ReadyToTest => {
                "indeterminate"
            }
            Self::Closed => "done",
        }
    }

    fn rank(self) -> usize {
        match self {
            Self::ToDo => 0,
            Self::InProgress => 1,
            Self::Pending => 2,
            Self::InReview => 3,
            Self::ReadyToTest => 4,
            Self::Closed => 5,
        }
    }

    fn by_id(id: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|status| status.transition_id() == id)
    }

    fn transition_id(self) -> &'static str {
        match self {
            Self::ToDo => "11",
            Self::InProgress => "21",
            Self::Pending => "31",
            Self::InReview => "41",
            Self::ReadyToTest => "51",
            Self::Closed => "61",
        }
    }

    fn is_done(self) -> bool {
        self.category() == "done"
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PrState {
    None,
    Open,
    Merged,
    ClosedUnmerged,
}

impl PrState {
    const ALL: [Self; 4] = [Self::None, Self::Open, Self::Merged, Self::ClosedUnmerged];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum JiraAnswer {
    StatusRead(JiraStatus),
    MoveMade,
    MoveRefused,
    NoWay,
    EmptyRead,
    FailedRead,
}

#[derive(Clone, Debug)]
enum Action {
    StepMove { event: StepEvent, sender: Sender },
    Jira(JiraAnswer),
    SetPr(PrState),
}

#[derive(Clone, Debug)]
struct Model {
    start_step: Step,
    step: Step,
    jira_status: JiraStatus,
    by_hand: bool,
    pr_state: PrState,
}

type StepPath = Vec<(StepEvent, Who<'static>)>;
type StepPaths = HashMap<&'static str, StepPath>;

struct ProofWorld {
    path: PathBuf,
    state_dir: StateDir,
    conn: Db,
    reg: Registry,
}

impl ProofWorld {
    fn new(name: &str, config: &Value) -> Self {
        let path = fresh_dir(&format!(
            "prw-proof-{}-{name}",
            RUN.fetch_add(1, Ordering::SeqCst)
        ));
        let state_dir = StateDir::new(&path);
        fs::write(state_dir.config(), config.to_string()).unwrap();
        let conn = store::open(std::path::Path::new(":memory:")).unwrap();
        let mut reg = Registry::default();
        step::register(&mut reg);
        let columns = json!({
            "1": {
                "at": NOW,
                "columns": [
                    ["To Do"],
                    ["In Progress"],
                    ["Pending"],
                    ["In Review"],
                    ["Ready to Test"],
                    ["Closed"]
                ]
            }
        });
        keep::Keep::on(&conn)
            .serve_put("tickets-board-columns", &columns.to_string())
            .unwrap();
        Self {
            path,
            state_dir,
            conn,
            reg,
        }
    }

    fn set_by_hand(&self, key: &str, on: bool) {
        let work = self.state_dir.ticket_work(&key.parse().unwrap());
        if on {
            fs::create_dir_all(&work).unwrap();
            fs::write(
                work.join("plan.md"),
                format!("Repo: orders\nBy hand: {HAND_TEXT}\n"),
            )
            .unwrap();
        } else {
            let _ = fs::remove_file(work.join("plan.md"));
        }
    }

    fn set_pr(&mut self, key: &str, pr_state: PrState) {
        let pr_key = "orders#7";
        self.conn
            .write(|tx| {
                tx.exec(
                    "DELETE FROM states WHERE tbl = ?1 AND key = ?2",
                    store::params![PR, pr_key],
                )?;
                tx.exec(
                    "DELETE FROM pictures WHERE tbl = ?1 AND key = ?2",
                    store::params![PR, pr_key],
                )
            })
            .unwrap();
        let state = match pr_state {
            PrState::None => return,
            PrState::Open => "waits_for_approval",
            PrState::Merged => "merged",
            PrState::ClosedUnmerged => "closed",
        };
        let picture = Picture {
            mine: true,
            ticket: key.parse().ok(),
            merged: pr_state == PrState::Merged,
            closed: pr_state == PrState::ClosedUnmerged,
            ..Picture::default()
        };
        keep::Keep::on(&self.conn)
            .put_picture(PR, pr_key, NOW, &serde_json::to_string(&picture).unwrap())
            .unwrap();
        self.conn
            .write(|tx| {
                tx.exec(
                    "INSERT OR REPLACE INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, ?3, 1, ?4, 'check', 'proof')",
                    store::params![PR, pr_key, state, NOW - 60],
                )
            })
            .unwrap();
    }

    fn reach(&mut self, key: &str, target: Step, paths: &StepPaths) {
        let path = paths
            .get(target.def().id)
            .unwrap_or_else(|| panic!("no path from start to {target:?}"));
        for &(event, who) in path {
            Ticket::of(&self.conn, key)
                .advance(&mut self.conn, &self.reg, event, "proof", who, NOW)
                .unwrap_or_else(|err| {
                    panic!("path to {target:?} failed on {event:?} by {who:?}: {err}")
                });
        }
        assert_eq!(Ticket::of(&self.conn, key).step(), Some(target));
    }

    fn follow(&mut self, board: &dyn TicketBoard, read: &Value) -> Vec<String> {
        let parts = crate::runparts::RunParts::new();
        let run = parts.run(&self.state_dir, Some(board));
        Moves {
            state_dir: &self.state_dir,
        }
        .follow(&self.reg, &mut self.conn, board, &run.claims(), read, NOW)
    }

    fn reset_ticket(&mut self) {
        self.set_pr(KEY, PrState::None);
        self.conn
            .write(|tx| {
                tx.exec("DELETE FROM states", [])?;
                tx.exec("DELETE FROM moves", [])
            })
            .unwrap();
        let _ = keep::Keep::on(&self.conn).note_del(LEFT_BY_HAND, KEY);
    }

    fn owner_in_list(&self, key: &str) -> String {
        KeyState::list(&self.conn, &self.reg, Some(TABLE))
            .unwrap()
            .into_iter()
            .find(|one| one.key == key)
            .map_or_else(String::new, |one| one.owner)
    }
}

impl Drop for ProofWorld {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn shortest_paths() -> StepPaths {
    let table = step::table();
    let mut paths: StepPaths = HashMap::new();
    let mut queue: VecDeque<(Option<Step>, StepPath)> = VecDeque::new();
    queue.push_back((None, Vec::new()));
    while let Some((current, trail)) = queue.pop_front() {
        for &event in StepEvent::ALL {
            for sender in Sender::ALL {
                let who = sender.who();
                let from_id = current.map(|step| step.def().id);
                let Some(row) = table.row(from_id, event.as_str(), who) else {
                    continue;
                };
                let Some(next) = Step::parse(row.to) else {
                    continue;
                };
                let next_id = next.def().id;
                if paths.contains_key(next_id) {
                    continue;
                }
                let mut next_trail = trail.clone();
                next_trail.push((event, who));
                paths.insert(next_id, next_trail.clone());
                queue.push_back((Some(next), next_trail));
            }
        }
    }
    paths
}

fn issue_row(key: &str, status: JiraStatus, mine: bool) -> Value {
    json!({
        "key": key,
        "title": "Proof ticket",
        "status": status.name(),
        "category": status.category(),
        "type": "Story",
        "subtask": false,
        "mine": mine,
        "sprint": {"id": 1, "state": "active"},
    })
}

fn board_ticket(key: &str, status: JiraStatus) -> BoardTicket {
    BoardTicket::from_rest(
        json!({
            "key": key,
            "fields": {
                "status": {
                    "name": status.name(),
                    "statusCategory": {"key": status.category()}
                },
                "issuetype": {"name": "Story"},
                "project": {"key": "PRJ"}
            }
        }),
        None,
        &[],
        false,
    )
    .unwrap()
}

fn all_transitions() -> Vec<Transition> {
    JiraStatus::ALL
        .into_iter()
        .map(|status| Transition {
            id: status.transition_id().into(),
            name: status.name().into(),
            to_name: status.name().into(),
            to_category: status.category().into(),
        })
        .collect()
}

fn mock_board(
    key: &str,
    status: JiraStatus,
    answer: JiraAnswer,
    moved: Arc<Mutex<Vec<String>>>,
) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    let key_owned = key.to_string();
    board.expect_site().returning(|| "https://jira.test".into());
    board.expect_comments().returning(|_| Ok(Vec::new()));
    board
        .expect_status_samples()
        .returning(|_, _, _| Ok(Vec::new()));
    match answer {
        JiraAnswer::FailedRead => {
            board.expect_read_ticket().returning(|_, _| {
                Err(Fail::Failed {
                    status: Some(503),
                    line: "jira down".into(),
                })
            });
            board.expect_transitions().returning(|_| {
                Err(Fail::Failed {
                    status: Some(503),
                    line: "jira down".into(),
                })
            });
            board.expect_move_ticket().returning(|_, _| {
                Err(Fail::Failed {
                    status: Some(503),
                    line: "jira down".into(),
                })
            });
        }
        JiraAnswer::NoWay => {
            board
                .expect_read_ticket()
                .returning(move |_, _| Ok(board_ticket(&key_owned, status)));
            board.expect_transitions().returning(|_| Ok(Vec::new()));
            board.expect_move_ticket().returning(|_, _| Ok(()));
        }
        JiraAnswer::MoveRefused => {
            board
                .expect_read_ticket()
                .returning(move |_, _| Ok(board_ticket(&key_owned, status)));
            board
                .expect_transitions()
                .returning(|_| Ok(all_transitions()));
            board.expect_move_ticket().returning(move |_, id| {
                moved.lock().unwrap().push(id.to_string());
                Err(Fail::Failed {
                    status: Some(400),
                    line: "move refused".into(),
                })
            });
        }
        JiraAnswer::StatusRead(_) | JiraAnswer::MoveMade | JiraAnswer::EmptyRead => {
            board
                .expect_read_ticket()
                .returning(move |_, _| Ok(board_ticket(&key_owned, status)));
            board
                .expect_transitions()
                .returning(|_| Ok(all_transitions()));
            board.expect_move_ticket().returning(move |_, id| {
                moved.lock().unwrap().push(id.to_string());
                Ok(())
            });
        }
    }
    board
}

fn assert_step_rules(
    world: &ProofWorld,
    key: &str,
    step: Step,
    by_hand: bool,
    jira_done: bool,
    context: &str,
) {
    let table = step::table();
    let def = step.def();
    let stage = Stage {
        conn: &world.conn,
        key,
        prs: &TicketPrs::read(&world.conn),
    }
    .of(&world.state_dir, None, None, false, None)
    .unwrap_or_else(|| panic!("rule 1 ({context}): Stage::of returned None for {step:?}"));
    let text = stage["text"].as_str().unwrap_or("");
    assert!(
        !text.is_empty(),
        "rule 1 ({context}): empty stage text for {step:?}"
    );
    assert!(
        !text.contains("nobody"),
        "rule 1 ({context}): stage text mentions nobody: {text}"
    );

    let list_owner = world.owner_in_list(key);
    if step != Step::Done {
        assert_ne!(
            def.owner,
            Owner::Nobody,
            "rule 1/4 ({context}): non-Done step {step:?} has Owner::Nobody"
        );
        assert_ne!(
            list_owner, "nobody",
            "rule 1 ({context}): non-Done step {step:?} lists nobody"
        );
        assert!(
            table.next_from(def.id).next().is_some(),
            "rule 4 ({context}): non-Done step {step:?} has no outgoing move"
        );
    }

    let has_left_note = keep::Keep::on(&world.conn)
        .note_get(LEFT_BY_HAND, key)
        .unwrap()
        .is_some();
    if by_hand
        && has_left_note
        && !jira_done
        && matches!(step, Step::NotYours | Step::MovingJira | Step::Done)
    {
        assert_ne!(
            list_owner, "nobody",
            "rule 1 ({context}): by-hand ticket at {step:?} lists nobody"
        );
        if step == Step::Done {
            assert_eq!(
                list_owner, "you",
                "rule 1 ({context}): by-hand ticket at Done must list you"
            );
        }
        assert!(
            text.starts_with("Yours"),
            "rule 1 ({context}): by-hand ticket at {step:?} must read Yours, got: {text}"
        );
        assert_eq!(
            LeftByHand::task(&world.conn, key, Some(def.id)).as_deref(),
            Some(format!("Yours: {HAND_TEXT}. Then close {key} in Jira.").as_str()),
            "rule 1 ({context}): LeftByHand::task mismatch"
        );
    }
}

fn assert_done_only_exits_on_reopened() {
    let table = step::table();
    let exits: Vec<&str> = table
        .next_from(Step::Done.def().id)
        .map(|row| row.event)
        .collect();
    assert_eq!(
        exits,
        vec![StepEvent::Reopened.as_str()],
        "rule 2: Done must exit only on reopened"
    );
}

fn assert_jira_move_rules(
    step_before: Step,
    jira_before: JiraStatus,
    by_hand: bool,
    moved_ids: &[String],
    context: &str,
) {
    if step_before == Step::Done {
        assert!(
            moved_ids.is_empty(),
            "rule 2 ({context}): Jira move made from Done: {moved_ids:?}"
        );
    }
    for id in moved_ids {
        let target = JiraStatus::by_id(id)
            .unwrap_or_else(|| panic!("unknown transition id {id} ({context})"));
        assert!(
            !jira_before.is_done(),
            "rule 2 ({context}): Jira move made out of done status {jira_before:?} to {target:?}"
        );
        assert!(
            target.rank() > jira_before.rank(),
            "rule 2 ({context}): Jira move went back or stayed: {jira_before:?} -> {target:?}"
        );
        if by_hand {
            assert!(
                !target.is_done(),
                "rule 3 ({context}): Jira move closed a by-hand ticket: {jira_before:?} -> {target:?}"
            );
            if matches!(
                step_before,
                Step::MovingJira | Step::YourCall | Step::Over | Step::NotYours
            ) {
                assert_eq!(
                    target.name(),
                    HAND_STATUS,
                    "rule 3 ({context}): merged by-hand ticket moved to {target:?} instead of {HAND_STATUS}"
                );
            }
        }
    }
}

#[test]
fn every_step_and_event_pair_keeps_the_state_machine_rules() {
    assert_done_only_exits_on_reopened();
    let paths = shortest_paths();
    for &step in Step::ALL {
        assert!(
            paths.contains_key(step.def().id),
            "rule 4: {step:?} is not reachable through Ticket::advance"
        );
    }

    let table = step::table();
    let config = json!({"me": "me", "tickets": {"auto_full": true}});
    for by_hand in [false, true] {
        let mut world = ProofWorld::new(if by_hand { "loop-hand" } else { "loop-plain" }, &config);
        world.set_by_hand(KEY, by_hand);
        for &from in Step::ALL {
            for &event in StepEvent::ALL {
                for sender in Sender::ALL {
                    world.reset_ticket();
                    world.reach(KEY, from, &paths);
                    if by_hand && matches!(from, Step::MovingJira | Step::YourCall | Step::Done) {
                        world.set_pr(KEY, PrState::Merged);
                        keep::Keep::on(&world.conn)
                            .note_put(LEFT_BY_HAND, KEY, &format!("1: {HAND_TEXT}"))
                            .unwrap();
                    }

                    let who = sender.who();
                    let expected = table.row(Some(from.def().id), event.as_str(), who);
                    let result = Ticket::of(&world.conn, KEY).advance(
                        &mut world.conn,
                        &world.reg,
                        event,
                        "proof",
                        who,
                        NOW + 60,
                    );
                    let stored = Ticket::of(&world.conn, KEY)
                        .step()
                        .unwrap_or_else(|| panic!("stored step disappeared for {KEY}"));

                    let ctx =
                        format!("by_hand={by_hand} from={from:?} event={event:?} who={who:?}");
                    if let Some(row) = expected {
                        assert!(result.is_ok(), "allowed move failed ({ctx}): {result:?}");
                        assert_eq!(
                            stored.def().id,
                            row.to,
                            "allowed move landed on wrong step ({ctx})"
                        );
                        if from == Step::Done {
                            assert_eq!(
                                event,
                                StepEvent::Reopened,
                                "rule 2 ({ctx}): Done exited on {event:?}"
                            );
                        }
                    } else {
                        assert!(
                            !matches!(result, Ok(Moved::Moved { .. })),
                            "unlisted move changed state ({ctx}): {result:?}"
                        );
                        assert_eq!(stored, from, "refused move changed stored step ({ctx})");
                    }

                    assert_step_rules(&world, KEY, stored, by_hand, false, &ctx);
                }
            }
        }
    }
}

#[test]
fn merged_ticket_at_moving_jira_with_empty_owed_writes_hand_note() {
    let config = json!({"me": "me", "tickets": {"auto_full": true}});
    let mut world = ProofWorld::new("empty-owed-hand", &config);
    let paths = shortest_paths();
    world.set_by_hand(KEY, true);
    world.set_pr(KEY, PrState::Merged);
    world.reach(KEY, Step::MovingJira, &paths);

    let moved = Arc::new(Mutex::new(Vec::new()));
    let board = mock_board(
        KEY,
        JiraStatus::Pending,
        JiraAnswer::StatusRead(JiraStatus::Pending),
        Arc::clone(&moved),
    );
    let read = json!({"rows": [issue_row(KEY, JiraStatus::Pending, false)]});
    let lines = world.follow(&board, &read);

    assert!(
        lines
            .iter()
            .any(|line| line.contains("left in Pending, a part by hand is left")),
        "expected left-by-hand line, got: {lines:?}"
    );
    assert!(
        keep::Keep::on(&world.conn)
            .note_get(LEFT_BY_HAND, KEY)
            .unwrap()
            .is_some(),
        "expected LeftByHand note to be written"
    );
    let stored = Ticket::of(&world.conn, KEY).step().unwrap();
    assert_step_rules(&world, KEY, stored, true, false, "empty-owed-hand");
    assert_jira_move_rules(
        Step::MovingJira,
        JiraStatus::Pending,
        true,
        &moved.lock().unwrap(),
        "empty-owed-hand",
    );
}

#[test]
fn done_ticket_with_by_hand_part_and_no_local_work_never_reads_done_nobody() {
    let config = json!({"me": "me", "tickets": {"auto_full": true}});
    let mut world = ProofWorld::new("done-nobody", &config);
    let paths = shortest_paths();
    world.set_by_hand(KEY, true);
    world.set_pr(KEY, PrState::Merged);
    world.reach(KEY, Step::Done, &paths);

    let moved = Arc::new(Mutex::new(Vec::new()));
    let board = mock_board(
        KEY,
        JiraStatus::Pending,
        JiraAnswer::StatusRead(JiraStatus::Pending),
        Arc::clone(&moved),
    );
    let read = json!({"rows": [issue_row(KEY, JiraStatus::Pending, true)]});
    world.follow(&board, &read);

    assert!(
        moved.lock().unwrap().is_empty(),
        "rule 2: Done ticket must make no Jira move"
    );
    assert!(
        keep::Keep::on(&world.conn)
            .note_get(LEFT_BY_HAND, KEY)
            .unwrap()
            .is_some(),
        "rule 1: Done ticket with By hand part must get LeftByHand note"
    );
    let stage = Stage {
        conn: &world.conn,
        key: KEY,
        prs: &TicketPrs::read(&world.conn),
    }
    .of(&world.state_dir, None, None, false, None)
    .unwrap();
    let text = stage["text"].as_str().unwrap_or("");
    assert!(
        text.starts_with("Yours"),
        "rule 1: Done ticket with By hand part must read Yours, got: {text}"
    );
    assert!(
        !text.contains("Done · nobody") && text != "Done",
        "rule 1: Done ticket with By hand part must never read Done · nobody, got: {text}"
    );
    assert_step_rules(&world, KEY, Step::Done, true, false, "done-nobody");
}

#[test]
fn a_ticket_back_from_over_to_pr_moves_once_at_most_and_never_back_in_jira() {
    let config = json!({"me": "me", "tickets": {"auto_full": true}});
    let paths = shortest_paths();
    for start in JiraStatus::ALL {
        let mut world = ProofWorld::new("over-to-pr", &config);
        world.reach(KEY, Step::Over, &paths);
        let mut status = start;
        let mut made = Vec::new();
        for (pr_state, event, step) in [
            (PrState::Open, StepEvent::PrOpened, Step::Pr),
            (PrState::ClosedUnmerged, StepEvent::PrClosed, Step::Over),
            (PrState::Open, StepEvent::PrOpened, Step::Pr),
        ] {
            world.set_pr(KEY, pr_state);
            Ticket::of(&world.conn, KEY)
                .advance(&mut world.conn, &world.reg, event, "proof", Who::Check, NOW)
                .unwrap();
            assert_eq!(Ticket::of(&world.conn, KEY).step(), Some(step));
            for _ in 0..2 {
                let moved = Arc::new(Mutex::new(Vec::new()));
                let board = mock_board(KEY, status, JiraAnswer::MoveMade, Arc::clone(&moved));
                let read = json!({"rows": [issue_row(KEY, status, true)]});
                world.follow(&board, &read);
                let moved = moved.lock().unwrap();
                let context = format!("from {start:?} at {step:?}");
                assert_jira_move_rules(step, status, false, &moved, &context);
                for id in moved.iter() {
                    status = JiraStatus::by_id(id).unwrap();
                    made.push(status);
                }
            }
        }
        let expected: &[JiraStatus] = match start {
            JiraStatus::ToDo | JiraStatus::InProgress => &[JiraStatus::Pending],
            JiraStatus::Pending
            | JiraStatus::InReview
            | JiraStatus::ReadyToTest
            | JiraStatus::Closed => &[],
        };
        assert_eq!(made, expected, "from {start:?}");
    }
}

struct TicketReference;

impl ReferenceStateMachine for TicketReference {
    type State = Model;
    type Transition = Action;

    fn init_state() -> BoxedStrategy<Self::State> {
        (
            select(Step::ALL),
            select(&JiraStatus::ALL[..]),
            any::<bool>(),
            select(&PrState::ALL[..]),
        )
            .prop_map(|(step, jira_status, by_hand, pr_state)| Model {
                start_step: step,
                step,
                jira_status,
                by_hand,
                pr_state,
            })
            .boxed()
    }

    fn transitions(_state: &Self::State) -> BoxedStrategy<Self::Transition> {
        let step_move = (select(StepEvent::ALL), select(&Sender::ALL[..]))
            .prop_map(|(event, sender)| Action::StepMove { event, sender });
        let status_read = select(&JiraStatus::ALL[..])
            .prop_map(|status| Action::Jira(JiraAnswer::StatusRead(status)));
        let jira_other = select(
            &[
                JiraAnswer::MoveMade,
                JiraAnswer::MoveRefused,
                JiraAnswer::NoWay,
                JiraAnswer::EmptyRead,
                JiraAnswer::FailedRead,
            ][..],
        )
        .prop_map(Action::Jira);
        let set_pr = select(&PrState::ALL[..]).prop_map(Action::SetPr);
        prop_oneof![
            3 => step_move,
            2 => status_read,
            2 => jira_other,
            1 => set_pr,
        ]
        .boxed()
    }

    fn apply(mut state: Self::State, transition: &Self::Transition) -> Self::State {
        match *transition {
            Action::StepMove { event, sender } => {
                let table = step::table();
                if let Some(row) =
                    table.row(Some(state.step.def().id), event.as_str(), sender.who())
                {
                    if let Some(next) = Step::parse(row.to) {
                        state.step = next;
                    }
                }
            }
            Action::Jira(JiraAnswer::StatusRead(status)) => {
                state.jira_status = status;
            }
            Action::Jira(
                JiraAnswer::MoveMade
                | JiraAnswer::MoveRefused
                | JiraAnswer::NoWay
                | JiraAnswer::EmptyRead
                | JiraAnswer::FailedRead,
            ) => {}
            Action::SetPr(pr_state) => {
                state.pr_state = pr_state;
            }
        }
        state
    }
}

struct TicketSystem {
    world: ProofWorld,
    jira_status: JiraStatus,
    by_hand: bool,
    pr_state: PrState,
    last_step_before: Step,
    last_jira_before: JiraStatus,
    last_moved: Vec<String>,
    now: i64,
}

impl StateMachineTest for TicketSystem {
    type SystemUnderTest = Self;
    type Reference = TicketReference;

    fn init_test(
        ref_state: &<Self::Reference as ReferenceStateMachine>::State,
    ) -> Self::SystemUnderTest {
        let config = json!({"me": "me", "tickets": {"auto_full": true}});
        let mut world = ProofWorld::new("prop", &config);
        let paths = shortest_paths();
        world.reach(KEY, ref_state.start_step, &paths);
        world.set_by_hand(KEY, ref_state.by_hand);
        world.set_pr(KEY, ref_state.pr_state);
        Self {
            world,
            jira_status: ref_state.jira_status,
            by_hand: ref_state.by_hand,
            pr_state: ref_state.pr_state,
            last_step_before: ref_state.start_step,
            last_jira_before: ref_state.jira_status,
            last_moved: Vec::new(),
            now: NOW,
        }
    }

    fn apply(
        mut state: Self::SystemUnderTest,
        _ref_state: &<Self::Reference as ReferenceStateMachine>::State,
        transition: <Self::Reference as ReferenceStateMachine>::Transition,
    ) -> Self::SystemUnderTest {
        state.now += 60;
        let step_before = Ticket::of(&state.world.conn, KEY).step().unwrap();
        state.last_step_before = step_before;
        state.last_jira_before = state.jira_status;
        state.last_moved.clear();

        match transition {
            Action::StepMove { event, sender } => {
                let _ = Ticket::of(&state.world.conn, KEY).advance(
                    &mut state.world.conn,
                    &state.world.reg,
                    event,
                    "prop",
                    sender.who(),
                    state.now,
                );
                let step_after = Ticket::of(&state.world.conn, KEY).step().unwrap();
                if step_before == Step::Done && event != StepEvent::Reopened {
                    assert_eq!(step_after, Step::Done, "rule 2: Done exited on {event:?}");
                }
            }
            Action::Jira(answer) => {
                if let JiraAnswer::StatusRead(status) = answer {
                    state.jira_status = status;
                    state.last_jira_before = status;
                }
                let moved = Arc::new(Mutex::new(Vec::new()));
                let board = mock_board(KEY, state.jira_status, answer, Arc::clone(&moved));
                let read = match answer {
                    JiraAnswer::EmptyRead => json!({"rows": []}),
                    JiraAnswer::StatusRead(_)
                    | JiraAnswer::MoveMade
                    | JiraAnswer::MoveRefused
                    | JiraAnswer::NoWay
                    | JiraAnswer::FailedRead => {
                        json!({"rows": [issue_row(KEY, state.jira_status, true)]})
                    }
                };
                state.world.follow(&board, &read);
                let recorded = moved.lock().unwrap().clone();
                if answer != JiraAnswer::MoveRefused {
                    if let Some(last_id) = recorded.last() {
                        if let Some(new_status) = JiraStatus::by_id(last_id) {
                            state.jira_status = new_status;
                        }
                    }
                }
                state.last_moved = recorded;
            }
            Action::SetPr(pr_state) => {
                state.pr_state = pr_state;
                state.world.set_pr(KEY, pr_state);
            }
        }
        state
    }

    fn check_invariants(
        state: &Self::SystemUnderTest,
        _ref_state: &<Self::Reference as ReferenceStateMachine>::State,
    ) {
        let step = Ticket::of(&state.world.conn, KEY)
            .step()
            .expect("ticket must keep a step");
        assert_step_rules(
            &state.world,
            KEY,
            step,
            state.by_hand,
            state.jira_status.is_done(),
            "prop",
        );
        assert_jira_move_rules(
            state.last_step_before,
            state.last_jira_before,
            state.by_hand,
            &state.last_moved,
            "prop",
        );
    }
}

prop_state_machine! {
    #![proptest_config(ProptestConfig::default())]

    #[test]
    fn random_sequences_of_events_and_jira_answers_keep_every_rule(
        sequential 1..=20 => TicketSystem
    );
}

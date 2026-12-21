use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use prw_core::cli::provider::MockProvider;
use prw_core::jira::ticket::{Person, Ticket, TicketStatus};
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_core::table::Who;
use prw_core::ticketboard::MockTicketBoard;
use prw_store::door::Machine;
use prw_store::registry::Registry;
use prw_store::store::{self, Db};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::TeammateWait;
use crate::event::StepEvent;
use crate::flow::Flow;
use crate::left::Left;
use crate::plan::Plan;
use crate::prs::TicketPrs;
use crate::read::Read;
use crate::say::OwnerLine;
use crate::stage::Stage;
use crate::step::{self, Step};
use crate::storywait::Wait;
use crate::ticket::Ticket as StoredTicket;
use crate::view::Tab;

static RUN: AtomicU32 = AtomicU32::new(0);

fn world(name: &str) -> (StateDir, Db, Registry) {
    let dir = prw_types::fresh_dir(&format!(
        "prw-teammate-{}-{name}",
        RUN.fetch_add(1, Ordering::SeqCst)
    ));
    let state_dir = StateDir::new(dir);
    let conn = store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    step::register(&mut reg);
    (state_dir, conn, reg)
}

fn story_row(key: &str, mine: bool, status: &str, category: &str) -> Value {
    json!({
        "key": key,
        "title": "Main story",
        "url": format!("https://jira.example/browse/{key}"),
        "status": status,
        "category": category,
        "type": "Story",
        "subtask": false,
        "priority": "Medium",
        "points": 3.0,
        "parent": null,
        "sprint": {"id": 1, "name": "Sprint 1", "state": "active"},
        "past": null,
        "assignee": if mine { "Me" } else { "Alex Doe" },
        "updated": "2026-12-01T10:00:00Z",
        "mine": mine,
        "blockedBy": [],
        "descriptionDoc": null,
        "components": []
    })
}

fn subtask_row(
    key: &str,
    parent: &str,
    assignee: &str,
    mine: bool,
    status: &str,
    category: &str,
) -> Value {
    json!({
        "key": key,
        "title": "Infra repair",
        "url": format!("https://jira.example/browse/{key}"),
        "status": status,
        "category": category,
        "type": "Sub-task",
        "subtask": true,
        "priority": "Medium",
        "points": null,
        "parent": {"key": parent, "title": "Main story"},
        "sprint": null,
        "past": null,
        "assignee": assignee,
        "updated": "2026-12-01T10:00:00Z",
        "mine": mine,
        "blockedBy": [],
        "descriptionDoc": null,
        "components": []
    })
}

fn read_data(rows: &[Value], family: &[Value]) -> Value {
    json!({
        "site": "https://jira.example",
        "at": "2026-12-02T10:00:00Z",
        "me": "Me",
        "meId": "me",
        "rows": rows,
        "family": family,
        "sprints": true,
        "points": true
    })
}

fn signed_in_board() -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board
        .expect_site()
        .returning(|| "https://jira.example".into());
    board.expect_signed_in().returning(|| true);
    board
}

fn put_step(conn: &mut Db, reg: &Registry, key: &str, target: Step) {
    if target == Step::Waits {
        Machine::<Step>::of(key, None)
            .advance(StepEvent::Wait, Who::App)
            .why("test")
            .send(conn, reg, 100)
            .unwrap();
        return;
    }
    Machine::<Step>::of(key, None)
        .advance(StepEvent::Read, Who::You)
        .why("test")
        .send(conn, reg, 100)
        .unwrap();
    let kept = prw_store::door::Kept::read(conn, crate::flow::TABLE, key)
        .unwrap()
        .unwrap();
    let event = if target == Step::Done {
        StepEvent::AllMerged
    } else {
        StepEvent::Reassigned
    };
    Machine::<Step>::of(key, Some(kept))
        .advance(event, Who::Check)
        .why("test")
        .send(conn, reg, 101)
        .unwrap();
}

#[test]
fn open_teammate_subtask_shows_wait_on_card_and_row() {
    let (dir, mut conn, reg) = world("open");
    let data = read_data(
        &[story_row("PRJ-10", true, "In Progress", "indeterminate")],
        &[subtask_row(
            "PRJ-12", "PRJ-10", "Alex Doe", false, "Open", "new",
        )],
    );
    Read::keep(&mut conn, Arc::new(data.clone()));
    put_step(&mut conn, &reg, "PRJ-10", Step::Done);

    let plan = Plan::of(&dir, "PRJ-10");
    let wait = TeammateWait::of(&conn, "PRJ-10").unwrap();
    let said = OwnerLine {
        state_dir: &dir,
        key: "PRJ-10",
        plan: &plan,
        prs: &TicketPrs::default(),
    }
    .of(&conn, wait.as_ref());
    assert_eq!(said["say"], "Waits on Alex Doe: PRJ-12, Open");
    assert_eq!(said["owner"], "Nothing for you now:");
    assert_eq!(said["tone"], "");
    assert_eq!(said["href"], "https://jira.example/browse/PRJ-12");

    let stage = Stage {
        conn: &conn,
        key: "PRJ-10",
        prs: &TicketPrs::default(),
    }
    .of(&dir, None, false, wait.as_ref())
    .unwrap();
    assert_eq!(stage["text"], "Waits on Alex Doe: PRJ-12, Open");
    assert_eq!(stage["href"], "https://jira.example/browse/PRJ-12");
    assert_ne!(stage["yours"], json!(true));

    let board = signed_in_board();
    let answer = Tab::answer(&dir, &conn, &board);
    assert_eq!(answer["waiting"], 0);
    let sprint = &answer["groups"][0]["sprints"][0];
    let row = &sprint["rows"][0];
    assert_eq!(row["key"], "PRJ-10");
    assert_eq!(row["stage"]["text"], "Waits on Alex Doe: PRJ-12, Open");
    assert_eq!(row["stage"]["href"], "https://jira.example/browse/PRJ-12");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn open_teammate_subtask_wins_over_not_yours() {
    let (dir, mut conn, reg) = world("notyours");
    let data = read_data(
        &[story_row("PRJ-10", false, "In Progress", "indeterminate")],
        &[subtask_row(
            "PRJ-12", "PRJ-10", "Alex Doe", false, "Open", "new",
        )],
    );
    Read::keep(&mut conn, Arc::new(data.clone()));
    put_step(&mut conn, &reg, "PRJ-10", Step::NotYours);

    let plan = Plan::of(&dir, "PRJ-10");
    let wait = TeammateWait::of(&conn, "PRJ-10").unwrap();
    let said = OwnerLine {
        state_dir: &dir,
        key: "PRJ-10",
        plan: &plan,
        prs: &TicketPrs::default(),
    }
    .of(&conn, wait.as_ref());
    assert_eq!(said["say"], "Waits on Alex Doe: PRJ-12, Open");
    assert_eq!(said["owner"], "Nothing for you now:");
    assert_eq!(said["tone"], "");

    let stage = Stage {
        conn: &conn,
        key: "PRJ-10",
        prs: &TicketPrs::default(),
    }
    .of(&dir, None, false, wait.as_ref())
    .unwrap();
    assert_eq!(stage["text"], "Waits on Alex Doe: PRJ-12, Open");
    assert_ne!(stage["yours"], json!(true));

    let board = signed_in_board();
    let answer = Tab::answer(&dir, &conn, &board);
    let row = &answer["groups"][0]["sprints"][0]["rows"][0];
    assert_eq!(row["now"]["text"], "Waits on Alex Doe: PRJ-12, Open");
    assert_eq!(row["now"]["href"], "https://jira.example/browse/PRJ-12");
    assert_eq!(row["now"]["tone"], "");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn closing_teammate_subtask_moves_ticket_on_and_clears_wait() {
    let (dir, mut conn, reg) = world("close");
    let open_data = read_data(
        &[story_row("PRJ-10", true, "In Progress", "indeterminate")],
        &[subtask_row(
            "PRJ-12", "PRJ-10", "Alex Doe", false, "Open", "new",
        )],
    );
    Read::keep(&mut conn, Arc::new(open_data.clone()));
    put_step(&mut conn, &reg, "PRJ-10", Step::Waits);

    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let flow = Flow {
        run: &crate::ticketrun::TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            sorting: &crate::runparts::RunParts::sorting(),
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
        reg: &reg,
        now: 200,
    };
    flow.follow(&mut conn, &open_data);
    assert_eq!(StoredTicket::of(&conn, "PRJ-10").step(), Some(Step::Waits));
    assert!(Wait::of(&dir, &conn, None, &open_data, "PRJ-10", 200).is_some());

    for closed_status in ["Closed", "Won't Do"] {
        let closed_data = read_data(
            &[story_row("PRJ-10", true, "Closed", "done")],
            &[subtask_row(
                "PRJ-12",
                "PRJ-10",
                "Alex Doe",
                false,
                closed_status,
                "done",
            )],
        );
        Read::keep(&mut conn, Arc::new(closed_data.clone()));
        assert_eq!(TeammateWait::of(&conn, "PRJ-10").unwrap(), None);
        assert!(Wait::of(&dir, &conn, None, &closed_data, "PRJ-10", 201).is_none());
    }

    let closed_data = read_data(
        &[story_row("PRJ-10", true, "Closed", "done")],
        &[subtask_row(
            "PRJ-12", "PRJ-10", "Alex Doe", false, "Closed", "done",
        )],
    );
    Read::keep(&mut conn, Arc::new(closed_data.clone()));
    flow.follow(&mut conn, &closed_data);
    assert_eq!(StoredTicket::of(&conn, "PRJ-10").step(), Some(Step::Done));

    let plan = Plan::of(&dir, "PRJ-10");
    let said = OwnerLine {
        state_dir: &dir,
        key: "PRJ-10",
        plan: &plan,
        prs: &TicketPrs::default(),
    }
    .of(&conn, TeammateWait::of(&conn, "PRJ-10").unwrap().as_ref());
    assert_eq!(said["say"], "the delivery is done.");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn own_and_unassigned_subtasks_do_not_create_teammate_wait() {
    let (dir, mut conn, _reg) = world("own");
    let data = read_data(
        &[
            story_row("PRJ-10", true, "In Progress", "indeterminate"),
            subtask_row("PRJ-11", "PRJ-10", "Me", true, "Open", "new"),
        ],
        &[subtask_row("PRJ-12", "PRJ-10", "", false, "Open", "new")],
    );
    Read::keep(&mut conn, Arc::new(data.clone()));
    assert_eq!(TeammateWait::of(&conn, "PRJ-10").unwrap(), None);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn one_open_and_one_done_names_only_open_and_two_open_counts_rest() {
    let (dir, mut conn, _reg) = world("many");
    let one_open = read_data(
        &[story_row("PRJ-10", true, "In Progress", "indeterminate")],
        &[
            subtask_row("PRJ-11", "PRJ-10", "Sam Roe", false, "Closed", "done"),
            subtask_row("PRJ-12", "PRJ-10", "Alex Doe", false, "Open", "new"),
        ],
    );
    Read::keep(&mut conn, Arc::new(one_open.clone()));
    assert_eq!(
        TeammateWait::of(&conn, "PRJ-10")
            .unwrap()
            .map(|wait| wait.text()),
        Some("Waits on Alex Doe: PRJ-12, Open".to_string())
    );

    let two_open = read_data(
        &[story_row("PRJ-10", true, "In Progress", "indeterminate")],
        &[
            subtask_row(
                "PRJ-13",
                "PRJ-10",
                "Sam Roe",
                false,
                "In Progress",
                "indeterminate",
            ),
            subtask_row("PRJ-12", "PRJ-10", "Alex Doe", false, "Open", "new"),
        ],
    );
    Read::keep(&mut conn, Arc::new(two_open.clone()));
    assert_eq!(
        TeammateWait::of(&conn, "PRJ-10")
            .unwrap()
            .map(|wait| wait.text()),
        Some("Waits on Alex Doe: PRJ-12, Open and 1 more".to_string())
    );
    let _ = fs::remove_dir_all(&dir);
}

fn board_of_other() -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me".parse().ok(),
            ..Person::default()
        })
    });
    board.expect_read_ticket().returning(|_, _| {
        Ok(Ticket {
            assignee: Some(Person {
                account_id: "other".parse().ok(),
                display_name: "Alex Doe".into(),
                ..Person::default()
            }),
            status: TicketStatus {
                name: "In Progress".into(),
                category: "indeterminate".into(),
            },
            ..Ticket::stub("PRJ-10".parse().unwrap())
        })
    });
    board
}

#[test]
fn left_stop_ignores_not_yours_while_waiting_on_teammate() {
    let (dir, mut conn, _reg) = world("leftstop");
    let data = read_data(
        &[story_row("PRJ-10", false, "In Progress", "indeterminate")],
        &[subtask_row(
            "PRJ-12", "PRJ-10", "Alex Doe", false, "Open", "new",
        )],
    );
    Read::keep(&mut conn, Arc::new(data.clone()));
    let board = board_of_other();

    assert_eq!(
        Left {
            state_dir: &dir,
            board: Some(&board),
        }
        .stop(&conn, "PRJ-10"),
        None
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn left_stop_gives_no_not_yours_when_the_kept_tickets_cannot_be_read() {
    let (dir, mut conn, _reg) = world("leftstop-unread");
    let data = read_data(
        &[story_row("PRJ-10", false, "In Progress", "indeterminate")],
        &[subtask_row(
            "PRJ-12", "PRJ-10", "Alex Doe", false, "Open", "new",
        )],
    );
    Read::keep(&mut conn, Arc::new(data.clone()));
    prw_store::testhelp::TestDb::rename_table(&dir.db(), "serve", "serve_gone").unwrap();
    let board = board_of_other();

    assert_eq!(
        Left {
            state_dir: &dir,
            board: Some(&board),
        }
        .stop(&conn, "PRJ-10"),
        None
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn left_stop_says_not_yours_when_no_teammate_waits() {
    let (dir, mut conn, _reg) = world("leftstop-alone");
    let data = read_data(
        &[story_row("PRJ-10", false, "In Progress", "indeterminate")],
        &[],
    );
    Read::keep(&mut conn, Arc::new(data.clone()));
    let board = board_of_other();

    assert_eq!(
        Left {
            state_dir: &dir,
            board: Some(&board),
        }
        .stop(&conn, "PRJ-10"),
        Some(
            "Stop: PRJ-10: it is not yours in Jira any more. Push nothing; leave your branch, your folder and the plan as they are."
                .to_string()
        )
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn page_read_parses_tickets_read_at_most_once_across_many_tickets() {
    let (dir, mut conn, reg) = world("parse-once");
    let mut rows = Vec::new();
    let mut family = Vec::new();
    for i in 0..150 {
        let key = format!("PRJ-{}", 1000 + i);
        rows.push(story_row(&key, true, "In Progress", "indeterminate"));
        if i % 5 == 0 {
            let sub = format!("PRJ-{}", 2000 + i);
            family.push(subtask_row(&sub, &key, "Alex Doe", false, "Open", "new"));
        }
        if i < 30 {
            put_step(&mut conn, &reg, &key, Step::Done);
            crate::work::Work {
                repo: "orders".into(),
                folder: "/work/orders".into(),
                branch: String::new(),
            }
            .keep(&mut conn, &key)
            .unwrap();
        }
    }
    let data = read_data(&rows, &family);
    Read::keep(&mut conn, Arc::new(data.clone()));

    let board = signed_in_board();
    crate::read::reset_kept_parses();
    let answer = Tab::answer(&dir, &conn, &board);
    assert_eq!(answer["count"], 150);
    assert_eq!(
        crate::read::kept_parses(),
        0,
        "Tab::answer must reuse the tickets-read this process kept"
    );

    crate::read::reset_kept_parses();
    let groups = Tab::groups_of(&dir, &conn, &board, &["PRJ-1000", "PRJ-1005", "PRJ-1010"]);
    assert_eq!(groups["ok"], true);
    assert_eq!(
        crate::read::kept_parses(),
        0,
        "Tab::groups_of must reuse the kept tickets-read parse"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn by_story_matches_in_rows_for_every_teammate_wait_case() {
    let data = read_data(
        &[
            story_row("PRJ-10", true, "In Progress", "indeterminate"),
            story_row("PRJ-20", true, "In Progress", "indeterminate"),
            story_row("PRJ-30", true, "In Progress", "indeterminate"),
            story_row("PRJ-40", true, "In Progress", "indeterminate"),
            story_row("PRJ-50", true, "In Progress", "indeterminate"),
            subtask_row("PRJ-31", "PRJ-30", "Me", true, "Open", "new"),
        ],
        &[
            subtask_row("PRJ-12", "PRJ-10", "Alex Doe", false, "Open", "new"),
            subtask_row("PRJ-21", "PRJ-20", "Sam Roe", false, "Closed", "done"),
            subtask_row("PRJ-41", "PRJ-40", "", false, "Open", "new"),
            subtask_row(
                "PRJ-52",
                "PRJ-50",
                "Sam Roe",
                false,
                "In Progress",
                "indeterminate",
            ),
            subtask_row("PRJ-51", "PRJ-50", "Alex Doe", false, "Open", "new"),
        ],
    );
    let all = crate::read::all(&data);
    let grouped = TeammateWait::by_story(&all);

    for story in ["PRJ-10", "PRJ-20", "PRJ-30", "PRJ-40", "PRJ-50"] {
        assert_eq!(
            grouped.get(story).cloned(),
            TeammateWait::in_rows(&all, story),
            "mismatch for {story}"
        );
    }
    assert_eq!(
        grouped.get("PRJ-10").map(TeammateWait::text),
        Some("Waits on Alex Doe: PRJ-12, Open".to_string())
    );
    assert_eq!(grouped.get("PRJ-20"), None);
    assert_eq!(grouped.get("PRJ-30"), None);
    assert_eq!(grouped.get("PRJ-40"), None);
    assert_eq!(
        grouped.get("PRJ-50").map(TeammateWait::text),
        Some("Waits on Alex Doe: PRJ-51, Open and 1 more".to_string())
    );
}

#[test]
fn kept_tickets_read_is_parsed_at_most_once_across_tab_and_claims_reads() {
    let (dir, mut conn, _reg) = world("shared-parse");
    let board = signed_in_board();

    let first = read_data(&[story_row("PRJ-1", true, "Open", "new")], &[]);
    Read::keep(&mut conn, Arc::new(first.clone()));

    crate::read::reset_kept_parses();
    let a1 = Tab::answer(&dir, &conn, &board);
    let a2 = Tab::answer(&dir, &conn, &board);
    let history = prw_store::claimed::Claims(&conn).read().expect("kept read");
    assert_eq!(a1["count"], 1);
    assert_eq!(a2["count"], 1);
    assert_eq!(history["rows"][0]["key"], "PRJ-1");
    assert_eq!(
        crate::read::kept_parses(),
        0,
        "two Tab::answer calls and one Claims::read must reuse the read this process kept"
    );

    let second = read_data(
        &[
            story_row("PRJ-1", true, "Open", "new"),
            story_row("PRJ-2", true, "Open", "new"),
        ],
        &[],
    );
    Read::keep(&mut conn, Arc::new(second.clone()));
    let a3 = Tab::answer(&dir, &conn, &board);
    assert_eq!(a3["count"], 2);
    assert_eq!(
        crate::read::kept_parses(),
        0,
        "a new keep_read is served as kept, without a parse"
    );

    let (raw_dir, raw_conn, _raw_reg) = world("shared-parse-unversioned");
    let raw = read_data(&[story_row("PRJ-9", true, "Open", "new")], &[]);
    prw_store::keep::Keep::on(&raw_conn)
        .serve_put(prw_store::claimed::READ, &raw.to_string())
        .expect("write raw read");
    crate::read::reset_kept_parses();
    let r1 = Tab::answer(&raw_dir, &raw_conn, &board);
    let after_first = crate::read::kept_parses();
    let r2 = Tab::answer(&raw_dir, &raw_conn, &board);
    assert_eq!(r1["count"], 1);
    assert_eq!(r2["count"], 1);
    assert!(after_first >= 1);
    assert!(
        crate::read::kept_parses() > after_first,
        "a row without a version must parse on every read"
    );

    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&raw_dir);
}

mod bytes {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    pub struct Counting;

    thread_local! {
        static BYTES: Cell<usize> = const { Cell::new(0) };
    }

    #[global_allocator]
    static ALLOC: Counting = Counting;

    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let _ = BYTES.try_with(|bytes| bytes.set(bytes.get() + layout.size()));
            unsafe { System.alloc(layout) }
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { System.dealloc(ptr, layout) }
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            let _ = BYTES.try_with(|bytes| bytes.set(bytes.get() + new_size));
            unsafe { System.realloc(ptr, layout, new_size) }
        }
    }

    pub fn of<T>(work: impl FnOnce() -> T) -> (T, usize) {
        let before = BYTES.get();
        let result = work();
        (result, BYTES.get() - before)
    }
}

#[test]
fn the_answer_allocates_little_beyond_the_rows_it_shows() {
    let (dir, mut conn, _) = world("answer-bytes");
    let rows: Vec<Value> = (0..200)
        .map(|i| {
            story_row(
                &format!("PRJ-{}", 1000 + i),
                true,
                "In Progress",
                "indeterminate",
            )
        })
        .collect();
    Read::keep(&mut conn, Arc::new(read_data(&rows, &[]).clone()));
    let board = signed_in_board();
    let _ = Tab::answer(&dir, &conn, &board);

    let (answer, answered) = bytes::of(|| Tab::answer(&dir, &conn, &board));
    let (_, one_copy) = bytes::of(|| Read::kept(&conn)["rows"].clone());

    assert_eq!(answer["count"], 200);
    assert!(
        answered <= one_copy * 12,
        "answer allocated {answered} bytes, one copy of the rows is {one_copy}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn two_open_teammate_subtasks_name_the_lower_number_first_not_the_lower_text() {
    let data = read_data(
        &[story_row("PRJ-1", true, "In Progress", "indeterminate")],
        &[
            subtask_row("PRJ-10", "PRJ-1", "Sam Roe", false, "Open", "new"),
            subtask_row("PRJ-9", "PRJ-1", "Alex Doe", false, "Open", "new"),
        ],
    );
    let all = crate::read::all(&data);

    let wait = TeammateWait::in_rows(&all, "PRJ-1").expect("a teammate wait");
    assert_eq!(wait.key, "PRJ-9");
    assert_eq!(wait.more, 1);
    assert_eq!(
        TeammateWait::by_story(&all)
            .get("PRJ-1")
            .map(|wait| wait.key.as_str()),
        Some("PRJ-9")
    );
}

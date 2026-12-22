use std::path::{Path, PathBuf};
use std::sync::Arc;

use prw_answers::tickets::Tickets;
use prw_core::state::table_of;
use prw_pr::engine::{TicketQuestions, PR};
use prw_pr::picture::Picture;
use prw_store::door::Call;
use prw_store::keep::Keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::flow::TABLE;
use crate::question::Question;
use crate::read::Read;
use crate::step::Step;
use crate::view::tests::signed_in;
use crate::view::Tab;
use crate::words::Words;
use crate::work::Work;

const NOW: i64 = 1_762_074_000;
const GOLDEN: &str = "src/tests/golden/tab.json";

pub(crate) struct World {
    path: PathBuf,
    pub dir: StateDir,
    pub conn: Db,
    reg: Registry,
}

impl World {
    pub fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("prw-tab-golden-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let dir = StateDir::new(&path);
        std::fs::write(
            dir.config(),
            json!({"me": "me", "repos": [], "tickets": {"auto_plan": true}}).to_string(),
        )
        .unwrap();
        let conn = prw_store::store::open(&dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<Step>());
        reg.add(table_of::<Question>());
        Self {
            path,
            dir,
            conn,
            reg,
        }
    }

    pub fn step(&mut self, key: &str, event: &str, by: &str) {
        Call {
            tbl: TABLE,
            key,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut self.conn, &self.reg, NOW)
        .unwrap();
    }

    pub fn deliver(&mut self, key: &str) {
        for (event, by) in [
            ("plan", "session:p"),
            ("pr_opened", "check"),
            ("merged", "check"),
            ("delivered", "check"),
            ("in_jira", "check"),
        ] {
            self.step(key, event, by);
        }
    }

    pub fn pr(&self, name: &str, ticket: &str) {
        self.picture(
            name,
            ticket,
            Picture {
                mine: true,
                author: "me".into(),
                ..Picture::default()
            },
        );
    }

    pub fn picture(&self, name: &str, ticket: &str, picture: Picture) {
        let picture = Picture {
            ticket: ticket.parse().ok(),
            ..picture
        };
        Keep::on(&self.conn)
            .put_picture(PR, name, 1000, &serde_json::to_string(&picture).unwrap())
            .unwrap();
    }

    fn asked_to_move(&self, key: &str) {
        Keep::on(&self.conn)
            .note_put(
                crate::standing::KIND,
                key,
                &json!({"column": "merged", "state": "asked", "point": "Done",
                    "said": "Move to Done?\nThe PR is merged"})
                .to_string(),
            )
            .unwrap();
    }

    pub fn keep(&mut self, rows: &[Value]) {
        Read::keep(
            &mut self.conn,
            Arc::new(
                json!({"site": "https://jira.example", "me": "Me", "meId": "me", "rows": rows,
                "family": [], "sprints": true}),
            ),
        );
    }

    pub fn typed(&self) -> Tickets {
        Tab::tickets(&self.dir, &self.conn, &signed_in()).unwrap()
    }

    fn json(&self) -> Value {
        Tab::answer(&self.dir, &self.conn, &signed_in())
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

pub(crate) fn sprint(id: u32, state: &str) -> Value {
    json!({"id": id, "name": format!("Sprint {id}"), "state": state,
        "start": format!("2026-11-{:02}T09:00:00Z", 2 + 14 * (id - 1)),
        "end": format!("2026-11-{:02}T17:00:00Z", 13 + 14 * (id - 1))})
}

pub(crate) struct Ticket<'a> {
    pub key: &'a str,
    pub status: &'a str,
    pub category: &'a str,
    pub mine: bool,
    pub parent: Option<&'a str>,
    pub sprint: Value,
}

impl Ticket<'_> {
    pub fn row(&self) -> Value {
        json!({
            "key": self.key,
            "title": format!("Gift flag part {}", self.key),
            "url": format!("https://jira.example/browse/{}", self.key),
            "status": self.status,
            "category": self.category,
            "type": if self.parent.is_some() { "Sub-task" } else { "Story" },
            "subtask": self.parent.is_some(),
            "parent": self.parent.map(|key| json!({"key": key, "title": "Gifts"})),
            "sprint": self.sprint,
            "priority": if self.key == "SHOP-7" { "High" } else { "Medium" },
            "points": if self.key == "SHOP-7" { json!(3) } else { Value::Null },
            "mine": self.mine,
            "assignee": if self.mine { "Me" } else { "Ana" },
        })
    }
}

pub(crate) fn open(key: &str) -> Ticket<'_> {
    Ticket {
        key,
        status: "Open",
        category: "new",
        mine: true,
        parent: None,
        sprint: sprint(2, "active"),
    }
}

fn fixture_rows() -> Vec<Value> {
    let past = |key: &'static str, sprint: Value| {
        let mut row = Ticket {
            status: "Closed",
            category: "done",
            sprint: Value::Null,
            ..open(key)
        }
        .row();
        row["past"] = sprint;
        row
    };
    vec![
        Ticket {
            status: "In Progress",
            category: "indeterminate",
            ..open("SHOP-1")
        }
        .row(),
        Ticket {
            parent: Some("SHOP-1"),
            ..open("SHOP-2")
        }
        .row(),
        Ticket {
            status: "In Progress",
            category: "indeterminate",
            parent: Some("SHOP-1"),
            ..open("SHOP-3")
        }
        .row(),
        open("SHOP-8").row(),
        open("SHOP-7").row(),
        open("SHOP-4").row(),
        open("SHOP-5").row(),
        Ticket {
            mine: false,
            ..open("SHOP-6")
        }
        .row(),
        Ticket {
            sprint: sprint(3, "future"),
            ..open("SHOP-10")
        }
        .row(),
        Ticket {
            sprint: Value::Null,
            ..open("SHOP-11")
        }
        .row(),
        past("SHOP-12", sprint(1, "closed")),
        past(
            "SHOP-13",
            json!({"id": 0, "name": "Sprint 0", "state": "closed",
                "start": "2026-10-19T09:00:00Z", "end": "2026-10-30T17:00:00Z"}),
        ),
        Ticket {
            status: "Closed",
            category: "done",
            sprint: Value::Null,
            ..open("SHOP-14")
        }
        .row(),
        Ticket {
            status: "In Progress",
            category: "indeterminate",
            sprint: Value::Null,
            ..open("SHOP-15")
        }
        .row(),
    ]
}

fn fixture() -> World {
    let mut world = World::new("fixture");
    let mut rows = fixture_rows();
    rows[0]["descriptionDoc"] = description("SHOP-1");
    world.keep(&rows);
    world.step("SHOP-3", "plan", "session:p");
    Work {
        repo: "orders".into(),
        folder: "/work/orders".into(),
        branch: "SHOP-3-gift-flag".into(),
    }
    .keep(&mut world.conn, "SHOP-3")
    .unwrap();
    world.pr("orders#4", "SHOP-4");
    world.asked_to_move("SHOP-5");
    world
}

fn golden_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(GOLDEN)
}

fn pretty(value: &impl serde::Serialize) -> String {
    serde_json::to_string_pretty(value).unwrap() + "\n"
}

fn keys(rows: &Value) -> Vec<&str> {
    rows.as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| row["key"].as_str())
        .collect()
}

#[test]
fn the_tab_answer_as_json_is_the_golden_one_byte_for_byte() {
    let world = fixture();
    let shown = pretty(&world.json());
    if std::env::var_os("PRW_GOLDEN_WRITE").is_some() {
        std::fs::write(golden_path(), &shown).unwrap();
    }
    let golden = std::fs::read_to_string(golden_path()).unwrap();
    assert!(shown == golden, "the answer moved from {GOLDEN}:\n{shown}");
}

#[test]
fn the_typed_tab_answer_is_the_golden_one() {
    let world = fixture();
    let golden: Tickets =
        serde_json::from_str(&std::fs::read_to_string(golden_path()).unwrap()).unwrap();
    assert_eq!(world.typed(), golden);
}

#[test]
fn the_typed_answer_reads_back_from_what_it_sends_unchanged() {
    let typed = fixture().typed();
    let sent = serde_json::to_string(&typed).unwrap();
    assert_eq!(serde_json::from_str::<Tickets>(&sent).unwrap(), typed);
}

#[test]
fn a_part_that_does_not_read_as_its_type_refuses_the_typed_read_as_before() {
    let world = fixture();
    TicketQuestions::change(&world.conn, "SHOP-1", |all| {
        all.push(json!({"id": "q1", "for": "plan", "asked": 5, "parts": {"title": "Which flag?"}}));
        Ok::<_, prw_types::failure::Failure>(())
    })
    .unwrap();
    let refused = Tab::tickets(&world.dir, &world.conn, &signed_in())
        .unwrap_err()
        .to_string();
    assert!(refused.contains("string"), "{refused}");
    assert_eq!(world.json()["count"], 11);
}

#[test]
fn the_golden_world_has_groups_stories_subtasks_and_the_asked_row_first() {
    let golden: Value =
        serde_json::from_str(&std::fs::read_to_string(golden_path()).unwrap()).unwrap();
    let ids: Vec<&str> = golden["groups"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|group| group["id"].as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "active:2",
            "started",
            "future:3",
            "backlog",
            "past:1",
            "older-sprints",
            "done"
        ]
    );
    let active = &golden["groups"][0]["sprints"];
    let open = active
        .as_array()
        .unwrap()
        .iter()
        .find(|fold| fold["id"] == "status:2:open")
        .unwrap();
    assert_eq!(
        keys(&open["rows"]),
        ["SHOP-5", "SHOP-4", "SHOP-8", "SHOP-7", "SHOP-6"],
        "the row that asks a Jira move first, then the one with a PR, then the rest as read"
    );
    let progress = active
        .as_array()
        .unwrap()
        .iter()
        .find(|fold| fold["id"] == "status:2:in progress")
        .unwrap();
    assert_eq!(keys(&progress["rows"]), ["SHOP-1"]);
    assert_eq!(keys(&progress["rows"][0]["subtasks"]), ["SHOP-2", "SHOP-3"]);
}

fn delivered(name: &str) -> World {
    let mut world = World::new(name);
    world.keep(&[Ticket {
        status: "In Review",
        category: "indeterminate",
        ..open("SHOP-20")
    }
    .row()]);
    Work {
        repo: "orders".into(),
        folder: "/work/orders".into(),
        branch: "SHOP-20-gift-flag".into(),
    }
    .keep(&mut world.conn, "SHOP-20")
    .unwrap();
    world.deliver("SHOP-20");
    world
}

#[test]
fn a_delivered_ticket_whose_session_asked_since_waits_for_you() {
    let mut world = delivered("asked-since");
    Words {
        session: "SHOP-20-orders-build",
        key: "SHOP-20",
    }
    .ask(&world.reg, &mut world.conn, "Which flag?", &[], NOW)
    .unwrap();

    let waiting = &world.json()["groups"][0];
    assert_eq!(waiting["title"], "Waiting for you");
    assert_eq!(keys(&waiting["rows"]), ["SHOP-20"]);
    let now = &waiting["rows"][0]["now"];
    assert_eq!(now["label"], "You:");
    assert_eq!(now["text"], "answer its question after its end.");
}

#[test]
fn a_delivered_ticket_with_no_question_says_the_delivery_is_done() {
    let shown = delivered("no-question").json();
    assert_eq!(shown["waiting"], 0);
    let row = &shown["groups"][0]["sprints"][0]["rows"][0];
    assert_eq!(row["key"], "SHOP-20");
    assert_eq!(row["card"]["say"], "the delivery is done.");
    assert_eq!(row["card"]["owner"], "Nothing for you now:");
}

fn many_rows(count: usize) -> Vec<Value> {
    (0..count)
        .map(|at| {
            let key = format!("SHOP-{}", 100 + at);
            let story = format!("SHOP-{}", 100 + at - at % 4);
            let state = ["active", "future", "active", "active"][at % 4];
            let mut row = Ticket {
                key: &key,
                status: ["Open", "In Progress", "In Review", "Open"][at % 3],
                category: ["new", "indeterminate", "indeterminate", "done"][at % 4],
                mine: at % 7 != 0,
                parent: (at % 4 != 0).then_some(story.as_str()),
                sprint: sprint(u32::try_from(2 + at % 2).unwrap(), state),
            }
            .row();
            row["descriptionDoc"] = description(&key);
            row
        })
        .collect()
}

fn description(key: &str) -> Value {
    let paragraph = |n: usize| {
        json!({"type": "paragraph", "content": [
            {"type": "text", "text": format!("{key}: step {n} of the gift flag, as the orders team asked."),
                "marks": [{"type": "strong"}]},
            {"type": "hardBreak"},
            {"type": "text", "text": "The order keeps the flag when it is copied or split."}
        ]})
    };
    json!({"type": "doc", "version": 1, "content": (0..30).map(paragraph).collect::<Vec<_>>()})
}

#[test]
#[ignore = "a timing, by hand in a release build: cargo nextest run --release -p prw-tickets --run-ignored only -E 'test(one_tab_read_of_1000_tickets)' --no-capture"]
fn one_tab_read_of_1000_tickets() {
    let mut world = World::new("thousand");
    let rows = many_rows(1000);
    world.keep(&rows);
    for at in (0..1000).step_by(9) {
        world.step(&format!("SHOP-{}", 100 + at), "plan", "session:p");
    }
    for at in (0..1000).step_by(5) {
        world.pr(&format!("orders#{}", at + 1), &format!("SHOP-{}", 100 + at));
    }
    let first = world.typed();
    assert!(first.count > 0);
    let runs = 5;
    let began = clock::begin();
    for _ in 0..runs {
        std::hint::black_box(world.typed());
    }
    let each = began.elapsed() / runs;
    eprintln!(
        "one tab read of {} tickets: {} ms",
        rows.len(),
        each.as_millis()
    );
}

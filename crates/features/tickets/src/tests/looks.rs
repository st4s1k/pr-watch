use std::fs;
use std::sync::Arc;

use prw_core::cli::provider::MockProvider;
use prw_core::jira::ticket::Ticket as JiraTicket;
use prw_core::notifier::MockNotifier;
use prw_core::ticketboard::MockTicketBoard;
use prw_store::store::{self, Db};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::Looks;
use crate::read::Read;
use crate::triage::Triage;
use crate::view::Tab;
use prw_types::fresh_dir;

const NOW: i64 = 1_762_074_000;

struct World {
    path: std::path::PathBuf,
    dir: StateDir,
    conn: Db,
    data: Value,
}

impl World {
    fn row(key: &str, story: Option<&str>) -> Value {
        json!({
            "key": key,
            "title": "Add the gift flag to orders",
            "url": format!("https://jira.example/browse/{key}"),
            "status": "Open",
            "category": "new",
            "subtask": story.is_some(),
            "parent": story.map(|key| json!({"key": key, "title": "Gifts"})),
            "sprint": {"id": 1, "name": "Sprint 1", "state": "active"},
            "mine": true,
            "assignee": "Me",
        })
    }

    fn of(stories: usize) -> Self {
        let path = fresh_dir(&format!("prw-looks-{stories}"));
        let dir = StateDir::new(&path);
        fs::write(
            dir.config(),
            json!({"me": "me", "tickets": {"auto_plan": true}}).to_string(),
        )
        .unwrap();
        let mut conn = store::open(&dir.db()).unwrap();
        let mut rows = Vec::new();
        for at in 0..stories {
            let story = format!("PRJ-{}", 1000 + at);
            rows.push(Self::row(&story, None));
            rows.push(Self::row(&format!("PRJ-{}", 20_000 + at), Some(&story)));
            rows.push(Self::row(&format!("PRJ-{}", 40_000 + at), Some(&story)));
        }
        let data = json!({
            "site": "https://jira.example",
            "at": "2026-12-02T10:00:00Z",
            "me": "Me",
            "meId": "me",
            "rows": rows,
            "family": [],
            "sprints": true,
        });
        Read::keep(&mut conn, Arc::new(data.clone()));
        Self {
            path,
            dir,
            conn,
            data,
        }
    }

    fn keys(&self) -> Vec<String> {
        self.data["rows"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|row| row["key"].as_str().map(String::from))
            .collect()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn board() -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board
        .expect_site()
        .returning(|| "https://jira.example".into());
    board.expect_signed_in().returning(|| true);
    board
        .expect_read_ticket()
        .returning(|key, _| Ok(JiraTicket::stub(key.clone())));
    board.expect_assign_ticket().returning(|_, _| Ok(()));
    board
}

fn looks_of_the_page(stories: usize) -> (usize, usize) {
    let world = World::of(stories);
    let keys = world.keys();
    let asked: Vec<&str> = keys.iter().map(String::as_str).collect();
    Looks::reset();
    let page = Tab::groups_of(&world.dir, &world.conn, &board(), &asked);
    assert_eq!(page["tickets"].as_object().unwrap().len(), stories * 3);
    (Looks::row_scans(), Looks::claim_reads())
}

fn looks_of_the_triage_step(stories: usize) -> (usize, usize) {
    let mut world = World::of(stories);
    let mut claude = MockProvider::new();
    claude.expect_turn().returning(|_| Ok("{}".into()));
    let claude = std::sync::Arc::new(claude);
    let sorting = crate::Sorting::new(std::sync::Arc::clone(&claude) as _);
    let notifier = MockNotifier::new();
    let parts = crate::triage::TriageParts {
        state_dir: &world.dir,
        claude: &*claude,
        notifier: &notifier,
        sorting: &sorting,
    };
    Looks::reset();
    Triage::follow(&parts, &mut world.conn, &board(), &world.data, NOW);
    sorting.settle();
    Triage::follow(&parts, &mut world.conn, &board(), &world.data, NOW);
    (Looks::row_scans(), Looks::claim_reads())
}

#[test]
fn the_groups_of_the_page_find_sub_tasks_and_claims_in_one_pass_at_any_size() {
    let small = looks_of_the_page(60);
    assert_eq!(small, looks_of_the_page(240));
}

#[test]
fn the_triage_step_finds_sub_tasks_and_claims_in_one_pass_at_any_size() {
    let small = looks_of_the_triage_step(60);
    assert_eq!(small, looks_of_the_triage_step(240));
}

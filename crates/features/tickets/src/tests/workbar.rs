use super::*;
use prw_core::state::table_of;
use prw_store::door::Call;
use prw_store::registry::Registry;

fn word(value: &Value) -> Vec<(&str, &str)> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|part| {
            (
                part["name"].as_str().unwrap(),
                part["state"].as_str().unwrap(),
            )
        })
        .collect()
}

fn states(step: Step, yours: bool) -> Vec<String> {
    WorkBar::parts(step, yours)
        .unwrap()
        .iter()
        .map(|part| part["state"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn parts_follow_the_step() {
    assert_eq!(states(Step::Build, false), ["done", "done", "run", "", ""]);
    assert_eq!(states(Step::PlanReady, true), ["done", "you", "", "", ""]);
    assert_eq!(states(Step::Read, false), ["run", "", "", "", ""]);
    assert_eq!(
        states(Step::Test, true),
        ["done", "done", "done", "you", ""]
    );
    assert_eq!(
        states(Step::Waits, false),
        ["", "", "", "", ""],
        "a subtask that waits for a sibling has done nothing yet"
    );
    let parts = json!(WorkBar::parts(Step::Build, false).unwrap());
    let names: Vec<&str> = word(&parts).iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["Read", "Plan", "Build", "Test", "PR"]);
}

#[test]
fn pr_done_and_stopped_give_no_bar() {
    for step in [
        Step::Pr,
        Step::Finishing,
        Step::MovingJira,
        Step::Done,
        Step::Over,
        Step::NotYours,
        Step::Stopped,
    ] {
        assert!(WorkBar::parts(step, false).is_none(), "{step:?}");
    }
}

fn kept(name: &str) -> (std::path::PathBuf, StateDir, Db) {
    let path = std::env::temp_dir().join(format!("prw-workbar-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let dir = StateDir::new(&path);
    let conn = prw_store::store::open(&dir.join("pr-watch.db")).unwrap();
    (path, dir, conn)
}

fn go(conn: &mut Db, key: &str, events: &[&str]) {
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    for event in events {
        Call {
            tbl: crate::flow::TABLE,
            key,
            event,
            by: if *event == "build_it" {
                "you"
            } else {
                "session:S-build"
            },
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(conn, &reg, 1_000_000)
        .unwrap();
    }
}

#[test]
fn a_story_shows_its_worked_subtask() {
    let (path, dir, mut conn) = kept("story");
    go(&mut conn, "S-2", &["plan", "written", "build_it"]);
    let subtasks = vec!["S-1".to_string(), "S-2".to_string()];
    let family = Family::new("S-0", &subtasks);
    let bar = WorkBar {
        conn: &conn,
        state_dir: &dir,
        prs: &TicketPrs::default(),
    }
    .of(&family)
    .unwrap();
    assert_eq!(bar["key"], "S-2", "S-1 has no step, S-2 builds");
    assert_eq!(
        word(&bar["parts"]),
        [
            ("Read", "done"),
            ("Plan", "done"),
            ("Build", "run"),
            ("Test", ""),
            ("PR", "")
        ]
    );
    drop(conn);
    drop(std::fs::remove_dir_all(path));
}

#[test]
fn a_ticket_with_no_subtask_shows_its_own_bar_and_none_after_its_pr() {
    let (path, dir, mut conn) = kept("alone");
    go(&mut conn, "T-1", &["plan", "written"]);
    let family = Family::new("T-1", &[]);
    let bar = |conn: &Db| {
        WorkBar {
            conn,
            state_dir: &dir,
            prs: &TicketPrs::default(),
        }
        .of(&family)
    };
    let planned = bar(&conn).unwrap();
    assert_eq!(planned["key"], "T-1");
    assert_eq!(
        planned["parts"][1]["state"], "you",
        "a plan ready waits for you"
    );
    go(&mut conn, "T-1", &["build_it", "test", "pr_opened"]);
    assert!(bar(&conn).is_none(), "a PR is open: My PRs has the card");
    drop(conn);
    drop(std::fs::remove_dir_all(path));
}

#[test]
fn the_stop_ask_of_a_ticket_names_the_key_and_what_stays() {
    let ask = WorkBar::stop_ask(&Family::new("S-9", &[]));
    assert_eq!(ask["title"], "Stop the session on S-9?");
    assert_eq!(
        ask["sub"],
        "Its session ends. Its branch, worktree and plan stay."
    );
}

#[test]
fn the_stop_ask_of_a_story_says_the_waiting_subtasks_never_start() {
    let subtasks = ["S-1".to_string(), "S-2".to_string()];
    let ask = WorkBar::stop_ask(&Family::new("S-9", &subtasks));
    assert_eq!(
        ask["title"], "Stop the work on S-9?",
        "a story has no session of its own"
    );
    assert_eq!(
        ask["sub"],
        "The subtask that runs ends its session. The ones waiting are dropped and never start. \
         Branches, worktrees and plans stay."
    );
}

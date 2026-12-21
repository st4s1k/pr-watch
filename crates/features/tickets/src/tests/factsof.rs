use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_pr::pictures::MERGED_NOTE;
use prw_store::door::LEFT_BY_HAND;
use prw_store::keep;
use prw_store::store::{self, Db};
use prw_types::statedir::StateDir;
use prw_types::PrNumber;
use serde_json::{json, Value};

use super::FactsOf;
use crate::rules::dev::Dev;
use crate::rules::pull::Pull;
use crate::rules::pullstate::PullState;
use crate::rules::storyfacts::StoryFacts;
use crate::storyrows::StoryRows;

static RUN: AtomicU32 = AtomicU32::new(0);
const MERGED_AT: &str = "2026-11-16T14:00:00Z";
const SHA: &str = "6cb88fb0123456";

fn world() -> (StateDir, Db) {
    let dir = std::env::temp_dir().join(format!(
        "prw-factsof-{}-{}",
        std::process::id(),
        RUN.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(dir);
    fs::write(
        state_dir.config(),
        json!({"repos": [{"repo": "acme/shop", "name": "shop"}]}).to_string(),
    )
    .unwrap();
    let conn = store::open(&state_dir.db()).unwrap();
    (state_dir, conn)
}

fn row(key: &str, status: &str, category: &str, mine: bool) -> Value {
    json!({"key": key, "title": format!("Title of {key}"), "url": format!("https://j.test/browse/{key}"),
        "status": status, "category": category, "subtask": true, "mine": mine,
        "assignee": if mine { "Me" } else { "Ana" }, "parent": {"key": "ABC-12", "title": "The story"}})
}

fn data(rows: &[Value]) -> Value {
    json!({"site": "https://j.test", "rows": rows, "family": []})
}

fn picture(conn: &Db, number: u64, ticket: &str, merged: bool, mine: bool) {
    let key = format!("shop#{number}");
    let one = Picture {
        key: key.clone(),
        mine,
        ticket: ticket.parse().ok(),
        merged,
        closed: merged,
        merged_at: if merged {
            MERGED_AT.into()
        } else {
            String::new()
        },
        merge_commit: if merged { SHA.parse().ok() } else { None },
        title: "ABC-13 Adds it".into(),
        ..Picture::default()
    };
    keep::Keep::on(conn)
        .put_picture(PR, &key, 1_000_000, &serde_json::to_string(&one).unwrap())
        .unwrap();
}

fn main_ci(conn: &Db, state: &str, commit: &str, read_at: &str) {
    let ci = json!({"state": state, "commit": commit, "readAt": read_at});
    keep::Keep::on(conn)
        .note_put("main-ci", "shop", &ci.to_string())
        .unwrap();
}

fn facts(state_dir: &StateDir, conn: &Db, data: &Value, named: &[String]) -> StoryFacts {
    let shelf = prw_pr::pictureshelf::PictureShelf::new();
    let prs = crate::prs::Pr::by_ticket_as_on(conn, &shelf, true);
    let rows = StoryRows::of(data);
    FactsOf {
        state_dir,
        conn,
        shelf: &shelf,
        rows: &rows,
        prs: &prs,
        before: None,
        named,
    }
    .story("ABC-12")
    .unwrap()
}

fn over(facts: &StoryFacts, key: &str) -> bool {
    facts.part(key).unwrap().over
}

#[test]
fn a_part_is_over_by_its_category_its_merged_pulls_or_its_note() {
    let (state_dir, conn) = world();
    let rows = [
        row("ABC-13", "Done", "done", true),
        row("ABC-14", "In Progress", "indeterminate", true),
        row("ABC-15", "In Progress", "indeterminate", true),
        row("ABC-16", "In Progress", "indeterminate", true),
    ];
    picture(&conn, 7, "ABC-14", true, true);
    keep::Keep::on(&conn)
        .note_put(MERGED_NOTE, "ABC-15", "shop#9")
        .unwrap();
    let story = facts(&state_dir, &conn, &data(&rows), &[]);
    assert!(over(&story, "ABC-13"), "category done");
    assert!(over(&story, "ABC-14"), "its pulls are merged");
    assert!(over(&story, "ABC-15"), "its note says merged");
    assert!(!over(&story, "ABC-16"), "nothing says it is over");
}

#[test]
fn a_reopened_part_is_never_over_and_a_pull_gone_stays_known_by_its_note() {
    let (state_dir, conn) = world();
    let rows = [row("ABC-13", "Reopened", "indeterminate", true)];
    picture(&conn, 7, "ABC-13", true, true);
    let story = facts(&state_dir, &conn, &data(&rows), &[]);
    assert!(!over(&story, "ABC-13"));

    let (state_dir, conn) = world();
    let rows = [row("ABC-13", "In Progress", "indeterminate", true)];
    keep::Keep::on(&conn)
        .note_put(MERGED_NOTE, "ABC-13", "shop#9")
        .unwrap();
    let story = facts(&state_dir, &conn, &data(&rows), &[]);
    let gone = Pull {
        repo: "shop".into(),
        slug: "acme/shop".into(),
        number: PrNumber::new(9),
        url: "https://github.com/acme/shop/pull/9".into(),
        ticket: "ABC-13".into(),
        title: String::new(),
        state: PullState::Merged {
            sha: String::new(),
            dev: Dev::Unknown,
        },
        mine: true,
    };
    assert_eq!(story.pulls, vec![gone]);
}

#[test]
fn a_merged_pull_waits_for_main_is_in_dev_or_is_not_known() {
    let rows = [row("ABC-13", "In Progress", "indeterminate", true)];
    let dev_of = |state: &str, commit: &str, read_at: &str| {
        let (state_dir, conn) = world();
        picture(&conn, 7, "ABC-13", true, true);
        main_ci(&conn, state, commit, read_at);
        facts(&state_dir, &conn, &data(&rows), &[]).pulls[0].dev()
    };
    assert_eq!(dev_of("running", SHA, "2026-11-16T14:00:30Z"), Dev::Waits);
    assert_eq!(dev_of("red", SHA, "2026-11-16T14:00:30Z"), Dev::Waits);
    assert_eq!(dev_of("green", SHA, "2026-11-16T14:00:30Z"), Dev::In);
    assert_eq!(dev_of("green", "other", "2026-11-16T14:05:00Z"), Dev::In);
    assert_eq!(
        dev_of("green", "other", "2026-11-16T14:00:30Z"),
        Dev::Unknown
    );
    assert_eq!(
        dev_of("running", "other", "2026-11-16T14:05:00Z"),
        Dev::Unknown
    );
}

#[test]
fn what_was_in_dev_stays_in_dev_and_what_was_waiting_stays_waiting() {
    let rows = [row("ABC-13", "In Progress", "indeterminate", true)];
    let (state_dir, conn) = world();
    picture(&conn, 7, "ABC-13", true, true);
    main_ci(&conn, "red", "other", "2026-11-16T14:00:30Z");
    let before_of = |dev: Dev| {
        let mut story = facts(&state_dir, &conn, &data(&rows), &[]);
        story.pulls[0].state = PullState::Merged {
            sha: "6cb88fb".into(),
            dev,
        };
        story
    };
    let data = data(&rows);
    let shelf = prw_pr::pictureshelf::PictureShelf::new();
    let prs = crate::prs::Pr::by_ticket_as_on(&conn, &shelf, true);
    let rows = StoryRows::of(&data);
    let now = |before: &StoryFacts| {
        FactsOf {
            state_dir: &state_dir,
            conn: &conn,
            shelf: &shelf,
            rows: &rows,
            prs: &prs,
            before: Some(before),
            named: &[],
        }
        .story("ABC-12")
        .unwrap()
        .pulls[0]
            .dev()
    };
    assert_eq!(now(&before_of(Dev::In)), Dev::In);
    assert_eq!(now(&before_of(Dev::Waits)), Dev::Waits);
    assert_eq!(now(&before_of(Dev::Unknown)), Dev::Unknown);
}

#[test]
fn a_teammates_pull_is_taken_only_when_the_comment_named_it() {
    let (state_dir, conn) = world();
    let rows = [
        row("ABC-13", "Done", "done", true),
        row("ABC-14", "In Progress", "indeterminate", false),
    ];
    picture(&conn, 5, "ABC-14", false, false);
    let without = facts(&state_dir, &conn, &data(&rows), &[]);
    assert_eq!(without.pulls.len(), 0);
    let named = ["shop#5".to_string()];
    let with = facts(&state_dir, &conn, &data(&rows), &named);
    assert_eq!(with.pulls.len(), 1);
    assert!(!with.pulls[0].mine);
    assert_eq!(with.pulls[0].url, "https://github.com/acme/shop/pull/5");
}

#[test]
fn a_story_with_no_subtask_is_its_own_part() {
    let (state_dir, conn) = world();
    let rows = [
        json!({"key": "ABC-12", "title": "Adds the price", "url": "https://j.test/browse/ABC-12",
        "status": "In Progress", "category": "indeterminate", "subtask": false, "mine": true, "assignee": "Me"}),
    ];
    let story = facts(&state_dir, &conn, &data(&rows), &[]);
    assert!(story.lone());
    assert_eq!(story.title, "Adds the price");
}

#[test]
fn a_merged_picture_that_also_says_closed_is_merged_and_not_closed() {
    let (state_dir, conn) = world();
    let rows = [row("ABC-13", "In Progress", "indeterminate", true)];
    picture(&conn, 7, "ABC-13", true, true);
    let story = facts(&state_dir, &conn, &data(&rows), &[]);
    assert_eq!(
        story.pulls[0].state,
        PullState::Merged {
            sha: "6cb88fb".into(),
            dev: Dev::Unknown
        }
    );
}

#[test]
fn a_hand_part_note_keeps_a_merged_part_open_until_its_status_is_the_one_for_qa() {
    let (state_dir, conn) = world();
    picture(&conn, 7, "ABC-13", true, true);
    keep::Keep::on(&conn)
        .note_put(LEFT_BY_HAND, "ABC-13", "7: check the job log")
        .unwrap();
    let pending = [row("ABC-13", "Pending", "indeterminate", true)];
    let story = facts(&state_dir, &conn, &data(&pending), &[]);
    let part = story.part("ABC-13").unwrap();
    assert!(part.by_hand && !part.over, "a merged part left by hand");

    let handed = [row("ABC-13", "Ready to Test", "indeterminate", true)];
    let story = facts(&state_dir, &conn, &data(&handed), &[]);
    let part = story.part("ABC-13").unwrap();
    assert!(part.by_hand && part.over, "handed to QA");
}

#[test]
fn a_status_the_user_named_for_testing_hands_the_part_to_qa() {
    let (state_dir, conn) = world();
    fs::write(
        state_dir.config(),
        json!({"repos": [{"repo": "acme/shop", "name": "shop"}],
            "tickets": {"testing_statuses": "In QA"}})
        .to_string(),
    )
    .unwrap();
    let rows = [row("ABC-13", "In QA", "indeterminate", true)];
    let story = facts(&state_dir, &conn, &data(&rows), &[]);
    assert!(over(&story, "ABC-13"));
}

#[test]
fn a_no_code_ticket_with_a_yours_part_at_moving_jira_or_your_call_stays_by_hand() {
    let set_step = |conn: &mut Db, reg: &prw_store::registry::Registry, event, who| {
        crate::ticket::Ticket::of(conn, "ABC-13")
            .advance(conn, reg, event, "test", who, 1)
            .unwrap();
    };

    let (state_dir, mut conn) = world();
    let mut reg = prw_store::registry::Registry::default();
    crate::register(&mut reg);
    let work = state_dir.ticket_work(&"ABC-13".parse().unwrap());
    fs::create_dir_all(&work).unwrap();
    fs::write(work.join("plan.md"), "## Steps\n\n- You: Sign the form\n").unwrap();
    fs::write(
        work.join("local.json"),
        json!({"parts": [{"part": "Sign the form", "result": "yours", "why": "seen"}]}).to_string(),
    )
    .unwrap();
    set_step(
        &mut conn,
        &reg,
        crate::event::StepEvent::Plan,
        prw_core::table::Who::Session("p"),
    );
    set_step(
        &mut conn,
        &reg,
        crate::event::StepEvent::ByHand,
        prw_core::table::Who::Session("p"),
    );
    set_step(
        &mut conn,
        &reg,
        crate::event::StepEvent::Worked,
        prw_core::table::Who::Session("l"),
    );

    let rows = [row("ABC-13", "In Progress", "indeterminate", true)];
    let read = data(&rows);
    let part = facts(&state_dir, &conn, &read, &[])
        .part("ABC-13")
        .unwrap()
        .clone();
    assert!(part.by_hand && !part.over, "at moving_jira");

    set_step(
        &mut conn,
        &reg,
        crate::event::StepEvent::NoWay,
        prw_core::table::Who::Check,
    );
    let part = facts(&state_dir, &conn, &read, &[])
        .part("ABC-13")
        .unwrap()
        .clone();
    assert!(part.by_hand && !part.over, "at your_call");

    crate::read::Read::keep(&mut conn, Arc::new(read.clone()));
    let parts = crate::runparts::RunParts::new();
    let run = parts.run(&state_dir, None);
    crate::claims::Claims { run: &run }
        .own(&reg, &mut conn, "ABC-13", "local", "Sign the form", 2)
        .unwrap();
    crate::steps::Steps::tick(&conn, "ABC-13", "Sign the form", true).unwrap();
    crate::steps::Steps::press_done(&state_dir, &conn, "ABC-13").unwrap();
    let part = facts(&state_dir, &conn, &read, &[])
        .part("ABC-13")
        .unwrap()
        .clone();
    assert!(!part.by_hand && part.over, "after steps pressed");

    let (state_dir, mut conn) = world();
    let work = state_dir.ticket_work(&"ABC-13".parse().unwrap());
    fs::create_dir_all(&work).unwrap();
    fs::write(work.join("plan.md"), "## Steps\n\n- You: Sign the form\n").unwrap();
    fs::write(
        work.join("local.json"),
        json!({"parts": [{"part": "Sign the form", "result": "pass", "why": "seen"}]}).to_string(),
    )
    .unwrap();
    set_step(
        &mut conn,
        &reg,
        crate::event::StepEvent::Plan,
        prw_core::table::Who::Session("p"),
    );
    set_step(
        &mut conn,
        &reg,
        crate::event::StepEvent::ByHand,
        prw_core::table::Who::Session("p"),
    );
    set_step(
        &mut conn,
        &reg,
        crate::event::StepEvent::Worked,
        prw_core::table::Who::Session("l"),
    );
    let part = facts(&state_dir, &conn, &read, &[])
        .part("ABC-13")
        .unwrap()
        .clone();
    assert!(!part.by_hand && part.over, "when passed");
}

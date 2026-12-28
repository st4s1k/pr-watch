use std::collections::{HashMap, HashSet};

use prw_pr::engine::PR;
use prw_pr::picture::{Picture, PrFlags};
use prw_store::keep;
use prw_store::store::{self, Db};
use prw_types::fresh_dir;
use prw_types::prkey::PrNumber;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::{Owed, Round};
use crate::prs::Pr;
use crate::read;
use crate::rules::standin::{OwnSubtaskRaw, Teammates};
use crate::step::Column;
use crate::storyrows::StoryRows;

fn make_row(key: &str, category: &str, mine: bool, story: Option<&str>) -> Value {
    let mut row = json!({
        "key": key,
        "status": "To Do",
        "category": category,
        "mine": mine,
    });
    if let Some(parent) = story {
        row["subtask"] = json!(true);
        row["parent"] = json!({"key": parent});
    }
    row
}

fn make_read(count: usize) -> Value {
    let rows: Vec<Value> = (0..count)
        .map(|i| {
            let key = format!("PRJ-{i}");
            let category = if i % 2 == 0 {
                read::TODO
            } else {
                "indeterminate"
            };
            let mine = i % 3 == 0;
            let story = (i % 4 == 0).then(|| format!("PRJ-S{}", i / 4));
            make_row(&key, category, mine, story.as_deref())
        })
        .collect();
    json!({"rows": rows})
}

#[test]
fn round_lookup_answers_story_yours_and_todo_including_missing() {
    let data = make_read(200);
    let round = Round::new(StoryRows::of(&data), HashMap::new(), HashSet::new());

    for i in 0..200 {
        let key = format!("PRJ-{i}");
        assert_eq!(round.todo(&key), i % 2 == 0);
        assert_eq!(round.yours(&key), i % 3 == 0);
        let expected_story = (i % 4 == 0).then(|| format!("PRJ-S{}", i / 4));
        assert_eq!(round.story_of(&key), expected_story.as_deref());
    }

    assert!(!round.todo("PRJ-MISSING"));
    assert!(!round.yours("PRJ-MISSING"));
    assert_eq!(round.story_of("PRJ-MISSING"), None);
}

#[test]
fn round_lookup_keeps_first_row_when_two_rows_share_a_key() {
    let data = json!({
        "rows": [
            make_row("PRJ-1", read::TODO, true, Some("PRJ-10")),
            make_row("PRJ-1", "done", false, Some("PRJ-20")),
        ]
    });
    let round = Round::new(StoryRows::of(&data), HashMap::new(), HashSet::new());

    assert!(round.todo("PRJ-1"));
    assert!(round.yours("PRJ-1"));
    assert_eq!(round.story_of("PRJ-1"), Some("PRJ-10"));
}

#[test]
fn round_lookup_work_grows_linearly_with_rows() {
    let small = make_read(100);
    let small_round = Round::new(StoryRows::of(&small), HashMap::new(), HashSet::new());
    for i in 0..100 {
        let key = format!("PRJ-{i}");
        let _ = (
            small_round.todo(&key),
            small_round.yours(&key),
            small_round.story_of(&key),
        );
    }
    let small_touches = small_round.row_touches();

    let large = make_read(1000);
    let large_round = Round::new(StoryRows::of(&large), HashMap::new(), HashSet::new());
    for i in 0..1000 {
        let key = format!("PRJ-{i}");
        let _ = (
            large_round.todo(&key),
            large_round.yours(&key),
            large_round.story_of(&key),
        );
    }
    let large_touches = large_round.row_touches();

    assert!(
        large_touches <= small_touches * 15,
        "expected linear work: 100 rows took {small_touches} touches, 1000 rows took {large_touches}"
    );
}

fn standing_at(mut row: Value, status: &str, assignee: &str) -> Value {
    row["status"] = json!(status);
    row["assignee"] = json!(assignee);
    row
}

fn world(name: &str) -> (StateDir, Db) {
    let state_dir = StateDir::new(fresh_dir(&format!("prw-standing-{name}")));
    let conn = store::open(&state_dir.db()).unwrap();
    (state_dir, conn)
}

fn finished_stories(count: usize) -> Value {
    let rows: Vec<Value> = (0..count)
        .flat_map(|i| {
            let story = format!("PRJ-{i}0");
            let subtask = |n: usize, category: &str, mine: bool| {
                make_row(&format!("PRJ-{i}{n}"), category, mine, Some(&story))
            };
            [
                make_row(&story, "indeterminate", true, None),
                standing_at(subtask(1, "indeterminate", true), "Ready to Test", "Me"),
                standing_at(subtask(2, "indeterminate", true), "Ready to Test", "Me"),
                standing_at(subtask(3, "done", false), "Closed", "Sam"),
            ]
        })
        .collect();
    json!({"rows": rows})
}

fn story_walk_touches(state_dir: &StateDir, conn: &Db, stories: usize) -> usize {
    let data = finished_stories(stories);
    let keys: Vec<&str> = read::all(&data)
        .iter()
        .filter_map(|row| row["key"].as_str())
        .collect();
    let round = Round::new(
        StoryRows::of(&data),
        HashMap::new(),
        keys.iter().map(ToString::to_string).collect(),
    );
    for key in keys {
        round.teammates(key);
        round.own_subtasks(conn, key);
        round.owed(state_dir, conn, key, Column::Merged, Some("Ready to Test"));
    }
    round.row_touches()
}

#[test]
fn story_walks_of_every_ticket_grow_linearly_with_rows() {
    let (state_dir, conn) = world("story-walks");
    let small = story_walk_touches(&state_dir, &conn, 10);
    let large = story_walk_touches(&state_dir, &conn, 100);
    let _ = std::fs::remove_dir_all(&state_dir);

    assert!(
        large <= small * 15,
        "expected linear work: 10 stories took {small} touches, 100 stories took {large}"
    );
}

#[test]
fn a_story_answers_from_its_own_subtasks_also_with_a_key_listed_twice() {
    let subtask = |key: &str, mine: bool, story: &str, status: &str, assignee: &str| {
        standing_at(
            make_row(key, "indeterminate", mine, Some(story)),
            status,
            assignee,
        )
    };
    let mut data = json!({
        "rows": [
            make_row("ABC-1", "indeterminate", true, None),
            subtask("ABC-2", true, "ABC-1", "Pending", "Me"),
            subtask("ABC-3", false, "ABC-1", "Closed", "Sam"),
            subtask("ABC-5", true, "ABC-1", "Ready to Test", "Me"),
            make_row("ABC-6", "indeterminate", true, None),
            make_row("ABC-10", "indeterminate", true, None),
            subtask("ABC-11", true, "ABC-10", "Pending", "Me"),
            subtask("ABC-12", false, "ABC-10", "To Do", " "),
            make_row("ABC-20", "indeterminate", true, None),
            subtask("ABC-31", true, "ABC-30", "Pending", "Me"),
            make_row("ABC-40", "indeterminate", true, None),
            subtask("ABC-41", true, "ABC-40", "Pending", "Me"),
            subtask("ABC-42", false, "ABC-40", "In Progress", "Sam"),
        ],
        "family": [
            make_row("ABC-5", "indeterminate", true, None),
            subtask("ABC-6", true, "ABC-1", "Pending", "Me"),
        ],
    });
    data["rows"][2]["category"] = json!("done");
    let finished = [
        "ABC-2", "ABC-5", "ABC-6", "ABC-11", "ABC-20", "ABC-31", "ABC-41",
    ];
    let round = Round::new(
        StoryRows::of(&data),
        HashMap::new(),
        finished.map(String::from).into(),
    );
    let (state_dir, conn) = world("own-subtasks");
    let own = |story: &str| -> Vec<(String, String)> {
        round
            .own_subtasks(&conn, story)
            .into_iter()
            .map(|OwnSubtaskRaw { key, at, .. }| (key, at.status))
            .collect()
    };
    let owed = |key: &str| -> Vec<(String, &'static str)> {
        round
            .owed(
                &state_dir,
                &conn,
                key,
                Column::Merged,
                Some("Ready to Test"),
            )
            .into_iter()
            .map(|Owed { issue, point, .. }| (issue, point))
            .collect()
    };
    let pairs = |of: &[(&str, &str)]| -> Vec<(String, String)> {
        of.iter()
            .map(|(key, status)| (key.to_string(), status.to_string()))
            .collect()
    };
    let moves = |of: &[(&str, &'static str)]| -> Vec<(String, &'static str)> {
        of.iter()
            .map(|(issue, point)| (issue.to_string(), *point))
            .collect()
    };

    for (story, teammates, subtasks) in [
        (
            "ABC-1",
            Teammates::Ended,
            &[
                ("ABC-2", "Pending"),
                ("ABC-5", "Ready to Test"),
                ("ABC-6", "Pending"),
            ][..],
        ),
        ("ABC-10", Teammates::None, &[("ABC-11", "Pending")]),
        ("ABC-20", Teammates::None, &[]),
        ("ABC-30", Teammates::None, &[("ABC-31", "Pending")]),
        ("ABC-40", Teammates::Open, &[("ABC-41", "Pending")]),
    ] {
        assert_eq!(round.teammates(story), teammates, "{story}");
        assert_eq!(own(story), pairs(subtasks), "{story}");
    }
    for (key, expected) in [
        ("ABC-2", &[("ABC-2", "merge"), ("ABC-1", "story")][..]),
        ("ABC-5", &[("ABC-1", "story"), ("ABC-5", "merge")]),
        ("ABC-6", &[("ABC-6", "story")]),
        ("ABC-11", &[("ABC-11", "merge"), ("ABC-10", "story")]),
        ("ABC-20", &[("ABC-20", "story")]),
        ("ABC-31", &[("ABC-31", "merge")]),
        ("ABC-41", &[("ABC-41", "merge"), ("ABC-40", "story")]),
    ] {
        assert_eq!(owed(key), moves(expected), "{key}");
    }
    let _ = std::fs::remove_dir_all(&state_dir);
}

fn put_open_pr(conn: &Db, number: u64, key: &str, draft: bool) -> Pr {
    let pr_key = format!("orders#{number}");
    let picture = Picture {
        mine: true,
        ticket: key.parse().ok(),
        flags: PrFlags {
            draft,
            ..Default::default()
        },
        ..Picture::default()
    };
    keep::Keep::on(conn)
        .put_picture(
            PR,
            &pr_key,
            1_700_000_000,
            &serde_json::to_string(&picture).unwrap(),
        )
        .unwrap();
    Pr {
        repo: "orders".into(),
        number: PrNumber::new(number),
        merged: false,
        closed: false,
        state_since: None,
    }
}

#[test]
fn draft_pr_on_open_ticket_owes_start_and_holds_pr_until_ready() {
    let (state_dir, conn) = world("draft-pr-open");
    let data = json!({
        "rows": [
            make_row("PRJ-1", read::TODO, true, None),
            make_row("PRJ-10", read::TODO, true, None),
            make_row("PRJ-11", read::TODO, true, Some("PRJ-10")),
            make_row("PRJ-20", "indeterminate", true, None),
            make_row("PRJ-21", read::TODO, true, Some("PRJ-20")),
            make_row("PRJ-30", "indeterminate", true, None),
            make_row("PRJ-40", read::TODO, true, None),
        ]
    });
    let mut prs = HashMap::new();
    prs.insert("PRJ-1".into(), vec![put_open_pr(&conn, 1, "PRJ-1", true)]);
    prs.insert(
        "PRJ-11".into(),
        vec![put_open_pr(&conn, 11, "PRJ-11", true)],
    );
    prs.insert(
        "PRJ-21".into(),
        vec![put_open_pr(&conn, 21, "PRJ-21", true)],
    );
    prs.insert(
        "PRJ-30".into(),
        vec![put_open_pr(&conn, 30, "PRJ-30", true)],
    );
    prs.insert(
        "PRJ-40".into(),
        vec![put_open_pr(&conn, 40, "PRJ-40", false)],
    );
    let round = Round::new(StoryRows::of(&data), prs, HashSet::new());
    let owed = |key: &str| -> Vec<(String, &'static str)> {
        round
            .owed(&state_dir, &conn, key, Column::PrOpened, None)
            .into_iter()
            .map(|Owed { issue, point, .. }| (issue, point))
            .collect()
    };

    assert_eq!(owed("PRJ-1"), vec![("PRJ-1".into(), "start")]);
    assert_eq!(
        owed("PRJ-11"),
        vec![("PRJ-11".into(), "start"), ("PRJ-10".into(), "start")]
    );
    assert_eq!(owed("PRJ-21"), vec![("PRJ-21".into(), "start")]);
    assert_eq!(owed("PRJ-30"), Vec::new());
    assert_eq!(owed("PRJ-40"), vec![("PRJ-40".into(), "pr")]);
    let _ = std::fs::remove_dir_all(&state_dir);
}

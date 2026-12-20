use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use super::Round;
use crate::read;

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
    let round = Round::new(&data, read::all(&data), HashMap::new(), HashSet::new());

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
    let round = Round::new(&data, read::all(&data), HashMap::new(), HashSet::new());

    assert!(round.todo("PRJ-1"));
    assert!(round.yours("PRJ-1"));
    assert_eq!(round.story_of("PRJ-1"), Some("PRJ-10"));
}

#[test]
fn round_lookup_work_grows_linearly_with_rows() {
    let small = make_read(100);
    let small_round = Round::new(&small, read::all(&small), HashMap::new(), HashSet::new());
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
    let large_round = Round::new(&large, read::all(&large), HashMap::new(), HashSet::new());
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

use super::*;

#[test]
fn a_stay_is_late_after_two_hours_once_and_not_when_old() {
    assert!(!due(0, LATE_LIMIT - 1, None), "not yet");
    assert!(due(0, LATE_LIMIT, None));
    assert!(!due(0, LATE_LIMIT + 60, Some(0)), "this stay was reported");
    assert!(
        due(100, LATE_LIMIT + 100, Some(0)),
        "a later stay is a new one"
    );
    assert!(
        !due(0, LATE_LIMIT + LATE_STALE + 1, None),
        "an old stay is left alone"
    );
}

#[test]
fn the_merged_word_tells_only_the_last_merge_to_write_the_note() {
    use crate::prs::Pr;
    use serde_json::json;
    let rows = |third: &str| {
        let row = |key: &str, title: &str, category: &str| json!({"key": key, "title": title, "category": category, "subtask": true, "parent": {"key": "API-1"}});
        vec![
            row("API-2", "Two columns", "In Progress"),
            row("API-3", "Tests only", third),
        ]
    };
    let pr = |number: &str, merged: bool| Pr {
        repo: "orders".into(),
        number: number.into(),
        merged,
        closed: false,
    };
    let prs: HashMap<String, Vec<Pr>> = HashMap::from([
        ("API-2".into(), vec![pr("167", true)]),
        ("API-3".into(), vec![pr("168", false)]),
    ]);

    let open_rows = rows("In Progress");
    let refs: Vec<&Value> = open_rows.iter().collect();
    let word = merged_word("API-2", "167", Some(&StoryRows::of(&refs, "API-1", &prs)));
    assert!(
        word.contains("not yours") && word.contains("skip"),
        "{word}"
    );
    assert!(word.contains("API-3"), "names the open subtask: {word}");
    assert!(!word.contains("Two columns"), "no list: {word}");

    let prs: HashMap<String, Vec<Pr>> = HashMap::from([
        ("API-2".into(), vec![pr("167", true)]),
        ("API-3".into(), vec![pr("168", true)]),
    ]);
    let word = merged_word("API-3", "168", Some(&StoryRows::of(&refs, "API-1", &prs)));
    assert!(word.contains("- API-2 Two columns (orders#167)"), "{word}");
    assert!(word.contains("- API-3 Tests only (orders#168)"), "{word}");
    assert!(!word.contains("not yours"), "{word}");

    let lone = merged_word("API-9", "5", None);
    assert!(
        lone.contains("last merge of the story")
            && !lone.contains("not yours")
            && !lone.contains("- "),
        "{lone}"
    );
}

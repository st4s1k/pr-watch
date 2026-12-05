use super::*;

#[test]
fn the_merged_word_tells_only_the_last_merge_to_write_the_note() {
    use crate::prs::Pr;
    use serde_json::json;
    let rows = |third: &str| {
        let row = |key: &str, title: &str, category: &str| json!({"key": key, "title": title, "category": category, "mine": true, "subtask": true, "parent": {"key": "PRJ-1"}});
        vec![
            row("PRJ-2", "Two columns", "In Progress"),
            row("PRJ-3", "Tests only", third),
        ]
    };
    let pr = |number: &str, merged: bool| Pr {
        repo: "orders".into(),
        number: number.into(),
        merged,
        closed: false,
    };
    let prs: HashMap<String, Vec<Pr>> = HashMap::from([
        ("PRJ-2".into(), vec![pr("167", true)]),
        ("PRJ-3".into(), vec![pr("168", false)]),
    ]);

    let open_rows = rows("In Progress");
    let refs: Vec<&Value> = open_rows.iter().collect();
    let word = merged_word("PRJ-2", "167", &StoryRows::of(&refs, "PRJ-1", &prs));
    assert!(
        word.contains("not yours") && word.contains("skip"),
        "{word}"
    );
    assert!(word.contains("PRJ-3"), "names the open subtask: {word}");
    assert!(!word.contains("Two columns"), "no list: {word}");

    let prs: HashMap<String, Vec<Pr>> = HashMap::from([
        ("PRJ-2".into(), vec![pr("167", true)]),
        ("PRJ-3".into(), vec![pr("168", true)]),
    ]);
    let word = merged_word("PRJ-3", "168", &StoryRows::of(&refs, "PRJ-1", &prs));
    assert!(word.contains("- PRJ-2 Two columns (orders#167)"), "{word}");
    assert!(word.contains("- PRJ-3 Tests only (orders#168)"), "{word}");
    assert!(!word.contains("not yours"), "{word}");

    let lone = merged_word("PRJ-9", "5", &StoryRows::of(&refs, "PRJ-9", &prs));
    assert!(
        lone.contains("last merge of the story")
            && !lone.contains("not yours")
            && !lone.contains("- "),
        "{lone}"
    );
}

fn hearer_of(sessions: &[(&str, Kind)]) -> Option<Hearer> {
    let path = std::env::temp_dir().join(format!(
        "prw-hearer-{}-{}",
        std::process::id(),
        sessions.len()
    ));
    let dir = StateDir::new(&path);
    let mut conn = prw_core::store::open(&dir.join("pr-watch.db")).unwrap();
    for (id, kind) in sessions {
        let record = Record {
            id: (*id).into(),
            kind: *kind,
            key: "PRJ-1".into(),
            host: (*id).into(),
            ..Record::default()
        };
        Record::claim(&mut conn, &record, false).unwrap();
        Record::set_state(&mut conn, id, prw_sessions::Session::Ended).unwrap();
    }
    let hearer = Ticket::of(&conn, "PRJ-1").merged_hearer(&conn);
    drop(std::fs::remove_dir_all(path));
    hearer
}

#[test]
fn the_merged_word_goes_to_the_build_session_and_never_to_the_plan() {
    match hearer_of(&[("PRJ-1-plan", Kind::Plan)]) {
        Some(Hearer::Plan(plan)) => assert_eq!(plan.id, "PRJ-1-plan", "a build goes on from it"),
        _ => panic!("a plan alone must start a build session"),
    }
    match hearer_of(&[("PRJ-1-plan", Kind::Plan), ("PRJ-1-build", Kind::Build)]) {
        Some(Hearer::Build(build)) => assert_eq!(build.id, "PRJ-1-build"),
        _ => panic!("the build session hears it"),
    }
    assert!(hearer_of(&[]).is_none());
}

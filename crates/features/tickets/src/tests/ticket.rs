use super::*;

const LIMIT: i64 = 2 * 3600;

#[test]
fn a_stay_is_late_after_its_limit_once_and_not_when_old() {
    assert!(!due(0, LIMIT - 1, LIMIT, None), "not yet");
    assert!(due(0, LIMIT, LIMIT, None));
    assert!(
        !due(0, LIMIT + 60, LIMIT, Some(0)),
        "this stay was reported"
    );
    assert!(
        due(100, LIMIT + 100, LIMIT, Some(0)),
        "a later stay is a new one"
    );
    assert!(
        !due(0, LIMIT + LATE_STALE + 1, LIMIT, None),
        "an old stay is left alone"
    );
}

#[test]
fn a_stay_left_over_a_weekend_asleep_is_still_reported() {
    let weekend = 3 * clock::DAY;
    prw_core::uncounted::paused(true, 0);
    prw_core::uncounted::paused(false, weekend);
    assert!(
        due(0, weekend + LIMIT + 60, LIMIT, None),
        "the sleep is not waiting"
    );
    assert!(
        !due(0, weekend + LIMIT + LATE_STALE + 1, LIMIT, None),
        "an old stay is old in awake time too"
    );
}

/// The step table with Finishing at 30 minutes, a ticket in it since `BEGAN` and a build session on the ticket.
/// What the check's `finish_late` says of it `minutes` later: the step's state.
fn finishing_after(minutes: i64, name: &str) -> String {
    finishing(minutes, name, true).state
}

/// The same with `session` false: no session of PR Watch's was ever on the ticket. The step's kept row after it.
fn finishing(minutes: i64, name: &str, session: bool) -> door::Kept {
    use prw_core::door::Call;
    use prw_core::state::table_of;
    use prw_core::table::Limit;

    const BEGAN: i64 = 1_000_000;
    let path = std::env::temp_dir().join(format!("prw-finish-{}-{name}", std::process::id()));
    let dir = StateDir::new(&path);
    let mut conn = prw_core::store::open(&dir.join("pr-watch.db")).unwrap();
    let mut table = table_of::<Step>();
    for state in &mut table.states {
        if state.id == "finishing" {
            state.limit = Some(Limit::send(30, "late"));
        }
    }
    let mut reg = Registry::default();
    reg.add(table);
    let record = Record {
        id: "PRJ-1-build".into(),
        kind: Kind::Build,
        key: "PRJ-1".into(),
        host: "PRJ-1-build".into(),
        ..Record::default()
    };
    if session {
        Record::claim(&mut conn, &record, false).unwrap();
    }
    let steps = [
        ("plan", "session:PRJ-1-build"),
        ("written", "session:PRJ-1-build"),
        ("build_it", "you"),
        ("test", "session:PRJ-1-build"),
        ("pr_opened", "session:PRJ-1-build"),
        ("merged", "check"),
    ];
    for (event, by) in steps {
        let call = Call {
            tbl: TABLE,
            key: "PRJ-1",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        };
        call.send(&mut conn, &reg, BEGAN).unwrap();
    }
    finish_late(&dir, &reg, &mut conn, BEGAN + minutes * 60);
    let kept = door::Kept::read(&conn, TABLE, "PRJ-1").unwrap().unwrap();
    drop(std::fs::remove_dir_all(path));
    kept
}

/// Passes without the change too (8fdcfbbbb made a step nobody is on go Over with no model); it holds that rule.
#[test]
fn finishing_with_no_session_ever_goes_over_and_asks_no_model() {
    let kept = finishing(1, "never", false);
    assert_eq!(kept.state, "over");
    assert_eq!(kept.why, "no session of PR Watch's is on it");
}

#[test]
fn finishing_goes_over_at_the_tables_number() {
    assert_eq!(finishing_after(29, "early"), "finishing");
    assert_eq!(finishing_after(31, "late"), "over");
}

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

use super::*;

#[test]
fn every_step_word_is_an_event_the_step_table_has() {
    let table = crate::step::table();
    for (word, event, target) in STEPS {
        assert!(
            table
                .rows
                .iter()
                .any(|row| row.event == event.as_str() && row.to == target),
            "{word}"
        );
    }
}

fn asked(given: &[(&str, Option<&str>)], note: bool) -> (Result<String, Error>, Vec<Value>) {
    let dir = std::env::temp_dir().join(format!(
        "prw-words-note-{}-{}",
        std::process::id(),
        given.len() + usize::from(note)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("q.json");
    std::fs::write(&file, r#"{"title": "Two columns are there already"}"#).unwrap();
    let file = file.to_string_lossy().into_owned();
    let mut conn = prw_store::store::open(&dir.join("pr-watch.db")).unwrap();
    let mut all: Vec<(&str, Option<&str>)> =
        vec![("--for", Some("architect")), ("--file", Some(&file))];
    all.extend_from_slice(given);
    let said = Words {
        session: "PRJ-2-orders-build",
        key: "PRJ-2",
    }
    .question(&mut conn, &all, note, 0);
    let listed = crate::Others::questions(&conn, &["PRJ-2"]);
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
    (said, listed)
}

#[test]
fn a_note_blocks_nothing_and_is_listed_as_a_note() {
    let (said, listed) = asked(&[("--note", None)], true);
    assert_eq!(
        said.unwrap(),
        "PRJ-2: note q1 for architect kept; it blocks nothing: go on with your pick"
    );
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0]["kind"], "note");
    assert_eq!(listed[0]["blocks"], "");
}

#[test]
fn a_note_flag_that_took_a_value_is_refused() {
    let (said, listed) = asked(&[("--note", Some("x"))], true);
    assert!(matches!(said, Err(Error::Usage(line)) if line.contains("--note goes last")));
    assert_eq!(listed, [] as [Value; 0]);
    let (said, listed) = asked(&[("--note", None), ("--blocks", Some("the build"))], true);
    assert!(matches!(said, Err(Error::Usage(_))));
    assert_eq!(listed, [] as [Value; 0]);
}

#[test]
fn blocks_none_stays_as_it_was() {
    let (said, listed) = asked(&[("--blocks", Some("none"))], false);
    assert_eq!(
        said.unwrap(),
        "PRJ-2: question q1 for architect kept; it blocks nothing: go on with the rest"
    );
    assert_eq!(listed[0]["kind"], "built");
}

#[test]
fn step_pr_at_pr_after_the_checks_move_is_no_error() {
    let dir = std::env::temp_dir().join(format!("prw-words-pr-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = prw_types::statedir::StateDir::new(dir.clone());
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(prw_core::state::table_of::<crate::step::Step>());
    for event in ["plan", "written", "build_it", "test", "pr_opened"] {
        prw_store::door::Call {
            tbl: crate::flow::TABLE,
            key: "API-6205",
            event,
            by: if event == "build_it" {
                "you"
            } else {
                "session:S-build"
            },
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000_000)
        .unwrap();
    }
    let sessions = prw_core::sessions::MockSessions::new();
    let programs = prw_core::programs::MockPrograms::new();
    let claude = prw_core::cli::provider::MockProvider::new();
    let notifier = prw_core::notifier::MockNotifier::new();
    let run = TicketRun {
        state_dir: &state_dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    let words = Words {
        session: "",
        key: "API-6205",
    };
    assert_eq!(
        words.step(&reg, &mut conn, &run, "pr", 1_000_000).unwrap(),
        "API-6205: step pr"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn pr_staged_at_pr_after_the_checks_move_says_the_pr_is_open() {
    let dir = std::env::temp_dir().join(format!("prw-words-staged-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = prw_types::statedir::StateDir::new(dir.clone());
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(prw_core::state::table_of::<crate::step::Step>());
    for event in ["plan", "written", "build_it", "test", "pr_opened"] {
        prw_store::door::Call {
            tbl: crate::flow::TABLE,
            key: "API-6205",
            event,
            by: if event == "build_it" {
                "you"
            } else {
                "session:S-build"
            },
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000_000)
        .unwrap();
    }
    let picture = prw_pr::picture::Picture {
        mine: true,
        ticket: "API-6205".parse().ok(),
        ..prw_pr::picture::Picture::default()
    };
    prw_store::keep::Keep::on(&conn)
        .put_picture(
            prw_pr::engine::PR,
            "ops#287",
            1_000_000,
            &serde_json::to_string(&picture).unwrap(),
        )
        .unwrap();
    let said = crate::firstpr::FirstPr {
        title: "",
        message_file: "",
        body_file: "",
        git: None,
        branches: None,
    }
    .open(&state_dir, &reg, &mut conn, "API-6205", "", 1_000_000)
    .unwrap();
    assert_eq!(said, "API-6205: ops#287 is open, no second PR");
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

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

fn stepped(
    state_dir: &prw_types::statedir::StateDir,
    reg: &Registry,
    conn: &mut Db,
    words: &Words<'_>,
    word: &str,
    now: i64,
) -> Result<String, Error> {
    let sessions = prw_core::sessions::MockSessions::new();
    let programs = prw_core::programs::MockPrograms::new();
    let claude = prw_core::cli::provider::MockProvider::new();
    let notifier = prw_core::notifier::MockNotifier::new();
    let run = TicketRun {
        state_dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    words.step(reg, conn, &run, word, now)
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
            key: "API-8170",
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
    let words = Words {
        session: "",
        key: "API-8170",
    };
    assert_eq!(
        stepped(&state_dir, &reg, &mut conn, &words, "pr", 1_000_000).unwrap(),
        "API-8170: step pr"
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
            key: "API-8170",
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
        ticket: "API-8170".parse().ok(),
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
    .open(&state_dir, &reg, &mut conn, "API-8170", "", 1_000_000)
    .unwrap();
    assert_eq!(said, "API-8170: ops#287 is open, no second PR");
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

const OVER_FROM: i64 = 1_000_000;
const REOPENED_AT: i64 = OVER_FROM + 900;

fn put_pr(conn: &mut Db, number: u32, merged_at: i64) {
    let key = format!("orders#{number}");
    let picture = prw_pr::picture::Picture {
        mine: true,
        ticket: "PRJ-1".parse().ok(),
        merged: true,
        closed: true,
        ..prw_pr::picture::Picture::default()
    };
    prw_store::keep::Keep::on(conn)
        .put_picture(
            prw_pr::engine::PR,
            &key,
            merged_at,
            &serde_json::to_string(&picture).unwrap(),
        )
        .unwrap();
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, 'merged', 1, ?3, 'check', 'merged')",
            prw_store::store::params![prw_pr::engine::PR, key, merged_at],
        )
    })
    .unwrap();
}

fn done_asked_in_over(
    name: &str,
    reopened: bool,
    merged_after_reopen: bool,
) -> Result<String, Error> {
    let dir = std::env::temp_dir().join(format!("prw-words-over-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = prw_types::statedir::StateDir::new(dir.clone());
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(prw_core::state::table_of::<crate::step::Step>());
    let first = ["read", "plan", "written", "build_it", "test", "pr_opened"];
    let merged_round: &[&str] = if reopened {
        &["merged", "delivered", "in_jira"]
    } else {
        &["merged", "late"]
    };
    let second: &[&str] = if reopened {
        &["written", "build_it", "test", "pr_opened", "pr_closed"]
    } else {
        &[]
    };
    let mut at = OVER_FROM;
    for event in first
        .iter()
        .chain(merged_round)
        .copied()
        .chain(std::iter::once("reopened").filter(|_| reopened))
        .chain(second.iter().copied())
    {
        if event == "reopened" {
            at = REOPENED_AT;
        }
        let by = match event {
            "read" | "build_it" => "you",
            "merged" | "in_jira" | "reopened" | "pr_closed" | "late" => "check",
            _ => "session:PRJ-1-orders-build",
        };
        prw_store::door::Call {
            tbl: crate::flow::TABLE,
            key: "PRJ-1",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, at)
        .unwrap();
        at += 10;
    }
    put_pr(&mut conn, 167, OVER_FROM + 200);
    if merged_after_reopen {
        put_pr(&mut conn, 168, REOPENED_AT + 500);
    }
    let said = stepped(
        &state_dir,
        &reg,
        &mut conn,
        &Words {
            session: "PRJ-1-orders-build",
            key: "PRJ-1",
        },
        "done",
        REOPENED_AT + 2_000,
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
    said
}

#[test]
fn done_on_a_reopened_ticket_in_over_is_refused_when_only_the_first_round_merged() {
    let said = done_asked_in_over("old-only", true, false);
    assert!(
        matches!(&said, Err(Error::Refused(line)) if line == "PRJ-1 is in over: no PR of it merged, so done does not apply"),
        "{said:?}"
    );
}

#[test]
fn done_on_a_reopened_ticket_in_over_moves_it_when_a_pr_merged_this_round() {
    assert_eq!(
        done_asked_in_over("new-merged", true, true).unwrap(),
        "PRJ-1: step done"
    );
}

#[test]
fn done_on_a_ticket_never_reopened_in_over_moves_it_with_its_merged_pr() {
    assert_eq!(
        done_asked_in_over("never", false, false).unwrap(),
        "PRJ-1: step done"
    );
}

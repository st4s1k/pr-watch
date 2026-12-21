use super::*;
use crate::lane::Direct;
use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_store::store;

const NOW: i64 = 2_000_000;

fn world(name: &str, looks: &[i64]) -> (Db, StateDir) {
    let dir = StateDir::new(
        std::env::temp_dir().join(format!("prw-judge-{}-{name}", std::process::id())),
    );
    let conn = store::open(&dir.join("pr-watch.db")).unwrap();
    keep::Keep::on(&conn)
        .note_put(LOOKS, "fix-1", &serde_json::json!(looks).to_string())
        .unwrap();
    (conn, dir)
}

fn session() -> Record {
    Record {
        kind: Kind::Fix,
        ..Record::new("fix-1".parse().unwrap())
    }
}

#[test]
fn a_fourth_look_in_12_hours_is_refused() {
    let hour = 3600;
    let (mut conn, dir) = world("four", &[NOW - 11 * hour, NOW - 5 * hour, NOW - hour]);
    let reach = Reach {
        state_dir: &dir,
        sessions: &MockSessions::new(),
        programs: &MockPrograms::new(),
        claude: &MockProvider::new(),
        notifier: &MockNotifier::new(),
    };
    let lane = Direct::on(&mut conn);
    let got = Judge::wake_through(&reach, &lane, &session(), Sign::Silent, NOW);
    assert!(matches!(got, Ok(false)));
    drop(std::fs::remove_dir_all(&*dir));
}

#[test]
fn looks_older_than_12_hours_do_not_count() {
    let hour = 3600;
    let old = [NOW - 13 * hour, NOW - 12 * hour - 1, NOW - 20 * hour];
    let (mut conn, dir) = world("old", &old);
    let judge = Judge {
        state_dir: &dir,
        sessions: &MockSessions::new(),
        programs: &MockPrograms::new(),
        claude: &MockProvider::new(),
        notifier: &MockNotifier::new(),
        jira: None,
        conn: &mut conn,
    };
    assert_eq!(judge.looks("fix-1", NOW), Vec::<i64>::new());
    drop(std::fs::remove_dir_all(&*dir));
}

#[test]
fn the_judge_is_told_the_sign_and_the_one_word_to_read() {
    let said = Judge::prompt(&session(), Sign::Looping);
    assert!(said.contains("ticket-workflow watch log fix-1"), "{said}");
    assert!(said.contains(Sign::Looping.says()), "{said}");
}

const KEY: &str = "orders#167";

fn look<'a>(tbl: &'a str, key: &'a str) -> KeyLook<'a> {
    KeyLook {
        tbl,
        key,
        state: "Fixing",
        found: "no fix session lives",
    }
}

#[test]
fn a_key_gets_its_own_3_looks_in_12_hours() {
    let hour = 3600;
    let (mut conn, dir) = world("key", &[]);
    keep::Keep::on(&conn)
        .note_put(
            LOOKS,
            KEY,
            &serde_json::json!([NOW - 11 * hour, NOW - 5 * hour, NOW - hour]).to_string(),
        )
        .unwrap();
    let mut judge = Judge {
        state_dir: &dir,
        sessions: &MockSessions::new(),
        programs: &MockPrograms::new(),
        claude: &MockProvider::new(),
        notifier: &MockNotifier::new(),
        jira: None,
        conn: &mut conn,
    };
    assert!(matches!(judge.wake_key(&look(PR, KEY), NOW), Ok(false)));
    assert!(Judge::spent(judge.conn, KEY, NOW));
    assert!(!Judge::spent(judge.conn, "fix-1", NOW));
    drop(std::fs::remove_dir_all(&*dir));
}

#[test]
fn the_judge_of_a_key_is_told_its_state_the_read_and_its_moves() {
    let pr = Judge::prompt_key(&look(PR, KEY));
    for part in [
        KEY,
        "Fixing",
        "no fix session lives",
        "ticket-workflow watch log orders#167",
        "note",
        "unblock",
        "give-up-rebase",
        "review",
        "your-call",
    ] {
        assert!(pr.contains(part), "{part}: {pr}");
    }
    assert_eq!(look(PR, KEY).moves().len(), 5);
    let step = Judge::prompt_key(&look(STEP, "PRJ-1"));
    assert_eq!(look(STEP, "PRJ-1").moves().len(), 2);
    assert!(
        step.contains("your-call") && !step.contains("unblock"),
        "{step}"
    );
}

#[test]
fn the_log_of_a_key_prints_its_state_last_moves_and_the_read() {
    let (mut conn, dir) = world("keylog", &[]);
    conn.write(|tx| tx.exec(
        "INSERT INTO states (tbl, key, state, version, since, \"by\", why) VALUES ('pr', ?1, 'fixing', 2, 1000, 'app', 'x')",
        [KEY],
    ))
    .unwrap();
    conn.write(|tx| tx.exec(
        "INSERT INTO moves (tbl, key, event, frm, \"to\", \"by\", at, why, version, refused) VALUES ('pr', ?1, 'fix', 'your_turn', 'fixing', 'app', 1000, 'two findings', 2, 0)",
        [KEY],
    ))
    .unwrap();
    Reread::keep(&mut conn, PR, KEY, 1000, "no fix session lives").unwrap();
    let text = Judge {
        state_dir: &dir,
        sessions: &MockSessions::new(),
        programs: &MockPrograms::new(),
        claude: &MockProvider::new(),
        notifier: &MockNotifier::new(),
        jira: None,
        conn: &mut conn,
    }
    .log_text(KEY)
    .unwrap();
    for part in [
        "orders#167 · fixing",
        "Last moves:",
        "your_turn -> fixing",
        "two findings",
        "The read found: no fix session lives",
        "ticket-workflow watch give-up-rebase orders#167",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    assert!(Judge {
        state_dir: &dir,
        sessions: &MockSessions::new(),
        programs: &MockPrograms::new(),
        claude: &MockProvider::new(),
        notifier: &MockNotifier::new(),
        jira: None,
        conn: &mut conn
    }
    .log_text("nobody#1")
    .is_err());
    drop(std::fs::remove_dir_all(&*dir));
}

#[test]
fn a_told_word_at_a_prompt_is_refused_with_nothing_sent_and_no_row() {
    let (mut conn, dir) = world("tellprompt", &[]);
    let waiting = Record {
        state: "waits_for_approval".into(),
        host: Some("fix-1".parse().unwrap()),
        ..session()
    };
    Record::claim(&mut conn, &waiting, false).unwrap();
    Record::set_state(&mut conn, &waiting.id, crate::Session::WaitsForApproval).unwrap();
    let got = Judge {
        state_dir: &dir,
        sessions: &MockSessions::new(),
        programs: &MockPrograms::new(),
        claude: &MockProvider::new(),
        notifier: &MockNotifier::new(),
        jira: None,
        conn: &mut conn,
    }
    .tell("fix-1", "go on", NOW);
    assert!(
        matches!(got, Err(Error::NotNow(_, crate::wait::Wait::Approval))),
        "{got:?}"
    );
    assert_eq!(
        WatchLog::read(&conn, "fix-1").lines(NOW),
        Vec::<String>::new()
    );
    drop(std::fs::remove_dir_all(&*dir));
}

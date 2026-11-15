use super::*;
use prw_core::store;

const NOW: i64 = 2_000_000;

fn world(name: &str, looks: &[i64]) -> (Connection, StateDir) {
    let dir = StateDir::new(
        std::env::temp_dir().join(format!("prw-judge-{}-{name}", std::process::id())),
    );
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    keep::note_put(
        &mut conn,
        LOOKS,
        "fix-1",
        &serde_json::json!(looks).to_string(),
    )
    .unwrap();
    (conn, dir)
}

fn session() -> Record {
    Record {
        id: "fix-1".into(),
        kind: Kind::Fix,
        ..Record::default()
    }
}

#[test]
fn a_fourth_look_in_12_hours_is_refused() {
    let hour = 3600;
    let (mut conn, dir) = world("four", &[NOW - 11 * hour, NOW - 5 * hour, NOW - hour]);
    let got = Judge {
        state_dir: &dir,
        conn: &mut conn,
    }
    .wake(&session(), Sign::Silent, NOW);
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
        conn: &mut conn,
    };
    assert!(judge.looks("fix-1", NOW).is_empty());
    drop(std::fs::remove_dir_all(&*dir));
}

#[test]
fn the_judge_is_told_the_sign_and_the_one_word_to_read() {
    let said = Judge::prompt(&session(), Sign::Looping);
    assert!(said.contains("prw watch log fix-1"), "{said}");
    assert!(said.contains(Sign::Looping.says()), "{said}");
}

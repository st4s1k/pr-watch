use super::*;

fn session(event: &str, event_at: i64) -> Record {
    Record {
        event: event.into(),
        event_at,
        began: 5,
        ..Record::default()
    }
}

#[test]
fn opus_is_named_by_any_model_word_that_holds_it() {
    assert!(
        Nudges::opus_named("opus")
            && Nudges::opus_named("opusplan")
            && Nudges::opus_named("claude-opus-5-5")
    );
    assert!(!Nudges::opus_named("sonnet") && !Nudges::opus("sonnet"));
    assert!(Nudges::opus("opus"));
}

#[test]
fn due_after_a_stop_or_the_idle_notice_idle_for_two_minutes() {
    assert!(!Nudges::due(&session("stop", 100), 0, 100 + IDLE - 1));
    assert!(Nudges::due(&session("stop", 100), 0, 100 + IDLE));
    assert!(Nudges::due(&session("idle", 100), 0, 100 + IDLE));
    assert!(!Nudges::due(&session("tool", 100), 0, 100 + IDLE));
    assert!(
        !Nudges::due(&session("stop", 100), 100, 1000),
        "it did not work since the last message"
    );
}

#[test]
fn a_message_may_still_come_while_the_last_is_fresh_or_the_session_worked_again() {
    use prw_core::store;
    let dir = std::env::temp_dir().join(format!("prw-nudges-{}", std::process::id()));
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let nudges = Nudges {
        note: "n",
        key: "k",
    };
    let sent = |conn: &mut Connection, count: u32| {
        keep::note_put(conn, "n", "k", &format!("5:{count}:5000")).unwrap();
    };
    let stopped = session("stop", 10);
    assert!(nudges.holds(&conn, &stopped, 1000), "none sent yet");
    sent(&mut conn, 1);
    assert!(nudges.holds(&conn, &stopped, 5000 + IDLE - 1), "just sent");
    assert!(!nudges.holds(&conn, &stopped, 5000 + IDLE), "no work since");
    assert!(
        nudges.holds(&conn, &session("stop", 6000), 9000),
        "worked again"
    );
    sent(&mut conn, LIMIT);
    assert!(
        !nudges.holds(&conn, &session("stop", 6000), 9000),
        "the limit"
    );
    drop(std::fs::remove_dir_all(dir));
}

#[test]
fn the_standing_paragraph_ends_on_the_destructive_actions_line() {
    assert!(STANDING.starts_with("A standing instruction from the user"));
    assert!(STANDING.ends_with("confirmation on risky or destructive actions."));
    assert!(!STANDING.contains("  "));
}

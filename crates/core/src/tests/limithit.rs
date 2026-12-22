use super::super::Cli;
use super::*;

fn at(text: &str) -> i64 {
    clock::parse(text).unwrap()
}

fn reset_at(said: &str, written: i64) -> Reset {
    let hit = LimitHit {
        text: said.into(),
        at: Some(written),
    };
    hit.reset_at(written + 5 * clock::DAY)
}

#[test]
fn a_reset_of_the_hour_is_the_next_time_it_names_in_this_zone() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "120");
    let said = "You've hit your session limit · resets 9pm (Europe/Athens)";
    assert_eq!(
        reset_at(said, at("2026-11-05T10:00:00Z")),
        Reset::Named(at("2026-11-05T19:00:00Z"))
    );
    assert_eq!(
        reset_at(said, at("2026-11-05T20:00:00Z")),
        Reset::Named(at("2026-11-06T19:00:00Z"))
    );
}

#[test]
fn a_reset_with_a_date_and_minutes_reads_and_a_misread_one_is_an_hour_on() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let since = at("2026-10-08T10:00:00Z");
    assert_eq!(
        reset_at(
            "You've hit your weekly limit · resets Oct 12 at 8:30am (UTC)",
            since
        ),
        Reset::Named(at("2026-10-12T08:30:00Z"))
    );
    assert_eq!(
        reset_at("Claude AI usage limit reached|1791000000", since),
        Reset::Guessed(since + NO_TIME),
        "an epoch past a week is misread"
    );
    assert_eq!(
        reset_at(
            "Claude AI usage limit reached|1791000000",
            at("2026-10-03T00:00:00Z")
        ),
        Reset::Named(1_791_000_000)
    );
    assert_eq!(
        reset_at("You've reached your Fable limit.", since),
        Reset::Guessed(since + NO_TIME)
    );
    assert_eq!(
        reset_at("resets Feb 30 at 8am", since),
        Reset::Guessed(since + NO_TIME)
    );
}

#[test]
fn a_hit_with_no_time_of_its_own_counts_from_when_it_was_seen() {
    let hit = LimitHit {
        text: "You've reached your Fable limit.".into(),
        at: None,
    };
    let seen = at("2026-10-08T10:00:00Z");
    assert_eq!(
        hit.reset_at(seen),
        Reset::Guessed(at("2026-10-08T11:00:00Z"))
    );
}

#[test]
fn an_agy_logs_last_answer_is_its_quota_error() {
    let dir = prw_types::fresh_dir("prw-limit-agy");
    let path = dir.join("transcript_full.jsonl");
    std::fs::write(
        &path,
        r#"{"step_index":1,"source":"MODEL","type":"PLANNER_RESPONSE","status":"ERROR","error":"RESOURCE_EXHAUSTED: quota exceeded","created_at":"2026-12-04T23:26:51Z","content":""}"#,
    )
    .unwrap();
    let hit = LimitHit::last_in(&SessionLog::at(Cli::Agy, path)).expect("agy limit found");
    assert!(hit.text.contains("RESOURCE_EXHAUSTED"), "{}", hit.text);
    assert_eq!(hit.at, Some(at("2026-12-04T23:26:51Z")));
    std::fs::remove_dir_all(&dir).unwrap();
}

use super::*;
use crate::cmds::usage::World;
use serde_json::json;

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../../fixtures/usage-answer.json")).unwrap()
}

#[test]
fn the_saved_answer_gives_dollars_and_cap() {
    let mut answer = fixture();
    assert_eq!(Extra::of(&answer), None, "the saved account has it off");
    answer["extra_usage"]["is_enabled"] = json!(true);
    answer["extra_usage"]["monthly_limit"] = json!(5000.0);
    assert_eq!(
        Extra::of(&answer),
        Some(Extra {
            used: 101.77,
            limit: Some(50.0)
        })
    ); // 10177 cents
    answer["extra_usage"]["monthly_limit"] = Value::Null;
    assert_eq!(Extra::of(&answer).unwrap().limit, None);
    answer["extra_usage"]["used_credits"] = Value::Null;
    assert_eq!(Extra::of(&answer), None, "no spent sum is none, never 0");
    answer.as_object_mut().unwrap().remove("extra_usage");
    assert_eq!(Extra::of(&answer), None);
}

#[test]
fn a_reading_is_kept_when_it_changed_or_after_an_hour() {
    let dir = std::env::temp_dir().join(format!("prw-extra-{}", std::process::id()));
    let w = World {
        tools: dir.clone(),
        claude: dir.clone(),
        tz: jiff::tz::TimeZone::UTC,
        fetch: Box::new(|| Ok(Value::Null)),
        kind: Box::new(|| None),
    };
    let now = 100 * DAY;
    let e = |used| Extra {
        used,
        limit: Some(50.0),
    };
    Extra::keep(&w, &e(1.0), now - 36 * DAY);
    Extra::keep(&w, &e(1.0), now - 36 * DAY + 60_000); // same, soon: no new reading
    assert_eq!(Extra::readings(&w).len(), 1);
    Extra::keep(&w, &e(1.0), now - 2 * HOUR);
    Extra::keep(&w, &e(2.0), now - HOUR);
    Extra::keep(&w, &e(2.0), now); // same, 60 min later: kept out
    Extra::keep(&w, &e(2.0), now + 61_000);
    let got = Extra::readings(&w);
    assert_eq!(
        got.iter().map(|r| r.1).collect::<Vec<_>>(),
        vec![1.0, 2.0, 2.0],
        "the 36 day old one went"
    );
    let _ = std::fs::remove_dir_all(dir);
}

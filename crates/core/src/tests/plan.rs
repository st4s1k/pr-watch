use super::*;
use serde_json::json;

fn week() -> Value {
    json!({"utilization": 99, "resets_at": "2026-11-09T07:00:00+00:00"})
}

#[test]
fn a_period_the_answer_lacks_is_a_limit_the_plan_does_not_have() {
    let named = |body: &Value| parse(body, Some("ultra".into())).unwrap();
    let missing = named(&json!({"seven_day": week()}));
    assert_eq!((missing.window, missing.window_reset), (None, None));
    assert_eq!(missing.kind.as_deref(), Some("ultra"));
    let null = named(&json!({"five_hour": null, "seven_day": week()}));
    assert_eq!(null.window, None);
    let idle =
        named(&json!({"five_hour": {"utilization": null, "resets_at": null}, "seven_day": week()}));
    assert_eq!((idle.window, idle.window_reset), (Some(0.0), None));
    assert_eq!(parse(&json!({"five_hour": null}), None), None);
}

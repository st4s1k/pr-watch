use prw_dev::cmds::usage::plan::Login;
use serde_json::{json, Value};

#[test]
fn the_plan_word_names_the_tier() {
    let of = |oauth: Value| Login::word(&oauth).unwrap();
    assert_eq!(
        of(json!({"subscriptionType": "max", "rateLimitTier": "default_claude_max_20x"})),
        "ultra"
    );
    assert_eq!(
        of(json!({"subscriptionType": "max", "rateLimitTier": "default_claude_max_5x"})),
        "max"
    );
    assert_eq!(
        of(json!({"subscriptionType": "pro", "rateLimitTier": "default_claude_pro_2x"})),
        "pro 2x"
    );
    assert_eq!(of(json!({"subscriptionType": "max"})), "max");
    assert_eq!(
        of(json!({"subscriptionType": "max", "rateLimitTier": "default_claude_max"})),
        "max"
    );
    assert_eq!(
        of(json!({"subscriptionType": "max", "rateLimitTier": ""})),
        "max"
    );
    assert_eq!(
        Login::word(&json!({"rateLimitTier": "default_claude_max_20x"})),
        None
    );
}

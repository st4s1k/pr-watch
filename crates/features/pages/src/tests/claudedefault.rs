use super::*;
use serde_json::json;

fn none(_: &str) -> Option<String> {
    None
}

#[test]
fn nothing_chosen_is_the_tables_first_and_the_settings_effort() {
    let claude = Claude::of(json!({"effortLevel": "high"}), none);
    assert_eq!(claude.models()[0].1, "Default · Opus 5.5");
    assert_eq!(claude.efforts("default")[0].1, "Default · High");
}

#[test]
fn the_model_and_the_effort_follow_claude_codes_order() {
    let settings = json!({"model": "sonnet[1m]", "effortLevel": "high", "env": {"ANTHROPIC_MODEL": "claude-haiku-4-5-20251001"},
            "modelSettings": {"claude-haiku-4-5": {"effortLevel": "low"}, "claude-opus-5-5": {"effortLevel": "max"}}});
    let claude = Claude::of(settings, none);
    assert_eq!(
        claude.models()[0].1,
        "Default · Haiku 4.5",
        "settings.json's env beats `model`"
    );
    assert_eq!(
        claude.effort("default"),
        "Low",
        "the model's own effort beats effortLevel"
    );
    assert_eq!(claude.effort("opus"), "Max");
    assert_eq!(claude.effort("sonnet"), "High");
    let env = |name: &str| (name == "CLAUDE_CODE_EFFORT_LEVEL").then(|| "xhigh".to_string());
    assert_eq!(
        Claude::of(json!({"effortLevel": "low"}), env).effort("opus"),
        "Extra high",
        "the env variable beats all"
    );
}

#[test]
fn when_nothing_tells_the_effort_says_claude_codes() {
    let claude = Claude::of(json!({}), none);
    assert_eq!(claude.efforts("opus")[0].1, "Default · Claude Code's");
    assert_eq!(claude.follows()["haiku"], "Claude Code's");
}

#[test]
fn an_alias_is_named_by_the_table_and_an_id_by_its_own_parts() {
    let claude = Claude::of(json!({"model": "opus"}), none);
    assert_eq!(claude.models()[0].1, "Default · Opus 5.5");
    let claude = Claude::of(json!({}), |n| {
        (n == "ANTHROPIC_MODEL").then(|| "us.anthropic.claude-sonnet-5-5-v1:0".to_string())
    });
    assert_eq!(claude.models()[0].1, "Default · Sonnet 5.5");
}

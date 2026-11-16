use super::*;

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
fn the_standing_paragraph_ends_on_the_destructive_actions_line() {
    assert!(STANDING.starts_with("A standing instruction from the user"));
    assert!(STANDING.ends_with("confirmation on risky or destructive actions."));
    assert!(!STANDING.contains("  "));
}

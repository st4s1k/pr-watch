use super::*;

fn at(text: &str) -> i64 {
    clock::parse(text).unwrap()
}

fn lines(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[test]
fn a_reset_of_the_hour_is_the_next_time_it_names_in_this_zone() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "120");
    let said = "You've hit your session limit · resets 9pm (Europe/Chisinau)";
    // 10:00 UTC is 12:00 there: 9pm is that evening, 19:00 UTC
    assert_eq!(
        PlanLimit::reset_at(said, at("2026-11-05T10:00:00Z")),
        at("2026-11-05T19:00:00Z")
    );
    // 20:00 UTC is 22:00 there: 9pm has passed, so it is tomorrow's
    assert_eq!(
        PlanLimit::reset_at(said, at("2026-11-05T20:00:00Z")),
        at("2026-11-06T19:00:00Z")
    );
}

#[test]
fn a_reset_with_a_date_and_minutes_reads_and_a_misread_one_is_an_hour_on() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let since = at("2026-10-08T10:00:00Z");
    assert_eq!(
        PlanLimit::reset_at(
            "You've hit your weekly limit · resets Oct 12 at 8:30am (UTC)",
            since
        ),
        at("2026-10-12T08:30:00Z")
    );
    assert_eq!(
        PlanLimit::reset_at("Claude AI usage limit reached|1791000000", since),
        since + NO_TIME,
        "an epoch past a week is misread"
    );
    assert_eq!(
        PlanLimit::reset_at(
            "Claude AI usage limit reached|1791000000",
            at("2026-10-03T00:00:00Z")
        ),
        1_791_000_000
    );
    assert_eq!(
        PlanLimit::reset_at("You've reached your Fable limit.", since),
        since + NO_TIME
    );
    assert_eq!(
        PlanLimit::reset_at("resets Feb 30 at 8am", since),
        since + NO_TIME
    );
}

#[test]
fn the_fable_limit_line_is_an_answer_that_names_fable() {
    let said = "You've reached your Fable limit";
    assert!(PlanLimit::says(said) && PlanLimit::starts(said));
    assert!(fable::is_fable(said));
    assert!(!fable::is_fable(
        "You've hit your session limit · resets 9pm (Europe/Chisinau)"
    ));
}

#[test]
fn the_screen_answer_is_claude_codes_own_line_near_the_end() {
    let shown = lines(&[
        "⏺ I will tell you: you've hit your limit is what it says",
        "  ⎿  You’ve hit your session limit · resets 9pm (Europe/Chisinau)",
        "",
        "> ",
    ]);
    assert_eq!(
        PlanLimit::on_screen(&shown).as_deref(),
        Some("You've hit your session limit · resets 9pm (Europe/Chisinau)")
    );
    assert_eq!(
        PlanLimit::on_screen(&lines(&["⏺ you've hit your limit, says the doc"])),
        None
    );
    assert!(PlanLimit::on_screen(&lines(&["Usage limit reached|1760000000"])).is_some());
}

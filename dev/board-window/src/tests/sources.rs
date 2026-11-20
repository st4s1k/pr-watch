use super::*;

fn read(on: bool, until: i64) -> Settings {
    let mut s = Settings { antigravity_on: on, api_credit: true, antigravity_until: Ok(Some(until).filter(|u| *u != 0)), ..Settings::default() };
    s.lanes.get_mut("tools").unwrap().source = Ok(Source::Antigravity);
    s
}

#[test]
fn the_hover_says_why_antigravity_does_not_run() {
    let ahead = Timestamp::now().as_second() + 3600;
    let when = Sources::back(&read(true, ahead), "").unwrap();
    assert_eq!(
        Sources::hover(&read(true, ahead), "tools"),
        Some(format!("Your pick is Antigravity. It is out of quota, so this runner runs on the subscription until {when}."))
    );
    assert_eq!(
        Sources::hover(&read(false, 0), "tools").as_deref(),
        Some("Your pick is Antigravity. It is off for all, so this runner runs on the subscription until you turn it on.")
    );
    assert_eq!(Sources::hover(&read(true, 0), "tools"), None, "it runs");
    assert_eq!(Sources::hover(&read(true, ahead - 7200), "tools"), None, "a time gone");
    assert_eq!(Sources::hover(&read(false, 0), "bugs"), None, "another source has no hover");
}

#[test]
fn the_hover_names_the_day_when_the_wait_ends_on_another() {
    let week = Timestamp::now().as_second() + 6 * 86_400; // a week's wait is never today's
    let date = Timestamp::from_second(week).unwrap().to_zoned(TimeZone::system()).strftime("%a %-d %b %H:%M");
    assert_eq!(
        Sources::hover(&read(true, week), "tools"),
        Some(format!("Your pick is Antigravity. It is out of quota, so this runner runs on the subscription until {date}."))
    );
}

#[test]
fn a_lane_is_on_antigravity_only_when_it_runs() {
    let ahead = Timestamp::now().as_second() + 3600;
    assert!(Sources::on_agy(&read(true, 0), "tools"));
    assert!(!Sources::on_agy(&read(true, ahead), "tools"));
    assert!(!Sources::on_agy(&read(false, 0), "tools"));
    assert!(!Sources::on_agy(&read(true, 0), "bugs"));
}

#[test]
fn a_low_claude_pool_is_skipped_but_antigravity_still_runs() {
    let mut s = read(true, 0);
    s.agy_low_until = Some(Timestamp::now().as_second() + 3600);
    assert!(Sources::agy_runs(&s), "Antigravity itself still runs");
    assert!(!Sources::on_agy(&s, "tools"), "its Claude pool is skipped, so the session runs on the subscription");
    assert_eq!(Sources::hover(&s, "tools"), None);
    assert_eq!(Sources::back(&s, ""), None, "the card does not say Antigravity is out of quota");
}

#[test]
fn an_order_lane_is_on_antigravity_when_its_first_ready_step_is() {
    let mut s = Settings { antigravity_on: true, api_credit: true, ..Settings::default() };
    assert!(!Sources::on_agy(&s, "bugs"), "the credit is the first step of the Build order");
    s.api_credit = false;
    assert!(Sources::on_agy(&s, "bugs"), "no credit: Antigravity's Claude is next");
    s.used_up = Ok(Some(Timestamp::now().as_second()));
    s.api_credit = true;
    assert!(Sources::on_agy(&s, "bugs"), "the credit rests an hour");
    s.antigravity_until = Ok(Some(Timestamp::now().as_second() + 3600));
    assert!(!Sources::on_agy(&s, "bugs"), "both rest: the subscription");
}

#[test]
fn a_claude_pool_under_ten_percent_is_skipped_like_the_session_does() {
    let mut s = Settings { antigravity_on: true, ..Settings::default() };
    assert!(Sources::on_agy(&s, "bugs"));
    s.agy_low_until = Some(Timestamp::now().as_second() + 3600); // the Plan order has only the Claude pool: its first ready step is the subscription
    assert!(!Sources::on_agy(&s, "bugs"));
}

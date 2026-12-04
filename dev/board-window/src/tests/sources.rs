use super::*;
use crate::reader::agy::{self, Keys};
use crate::reader::sources::{Pool, Way};

const GEMINI: Step = Step::Agy(Pool::Gemini, Way::Subscription);

fn read(on: bool, until: i64) -> Settings {
    let mut s = Settings {
        antigravity_on: on,
        api_credit: true,
        antigravity_until: Ok(Some(until).filter(|u| *u != 0)),
        ..Settings::default()
    };
    s.lanes.get_mut("tools").unwrap().source = Ok(Source::Antigravity);
    s
}

fn with_orders(s: &mut Settings, order: &[Step]) {
    s.orders.plan = order.to_vec();
    s.orders.build = order.to_vec();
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
    assert_eq!(
        Sources::hover(&read(true, ahead - 7200), "tools"),
        None,
        "a time gone"
    );
    assert_eq!(
        Sources::hover(&read(false, 0), "bugs"),
        None,
        "another source has no hover"
    );
}

#[test]
fn the_hover_names_the_day_when_the_wait_ends_on_another() {
    let week = Timestamp::now().as_second() + 6 * 86_400;
    let date = Timestamp::from_second(week)
        .unwrap()
        .to_zoned(TimeZone::system())
        .strftime("%a %-d %b %H:%M");
    assert_eq!(
        Sources::hover(&read(true, week), "tools"),
        Some(format!("Your pick is Antigravity. It is out of quota, so this runner runs on the subscription until {date}."))
    );
}

#[test]
fn a_lane_is_on_antigravity_only_when_it_runs() {
    let ahead = Timestamp::now().as_second() + 3600;
    assert!(Sources::off_subscription(&read(true, 0), "tools"));
    assert!(!Sources::off_subscription(&read(true, ahead), "tools"));
    assert!(!Sources::off_subscription(&read(false, 0), "tools"));
    assert!(
        Sources::off_subscription(&read(true, 0), "bugs"),
        "its Order pick starts on Antigravity Claude subscription, which is on"
    );
}

#[test]
fn an_order_lane_is_on_antigravity_when_its_first_ready_step_is() {
    let mut s = Settings {
        antigravity_on: true,
        api_credit: true,
        ..Settings::default()
    };
    s.orders.plan = vec![Step::Api, Step::Subscription];
    s.orders.build = vec![Step::Api, GEMINI, Step::Subscription];
    assert!(
        Sources::off_subscription(&s, "bugs"),
        "the credit is the first step of both orders and runs: the Claude week is not asked"
    );
    s.api_credit = false;
    assert!(
        !Sources::off_subscription(&s, "bugs"),
        "no credit: the Plan order has no Antigravity step, so a plan runs on the subscription"
    );
    s.orders.plan = s.orders.build.clone();
    assert!(
        Sources::off_subscription(&s, "bugs"),
        "Gemini subscription is next in both orders"
    );
    s.used_up = Ok(Some(Timestamp::now().as_second()));
    s.api_credit = true;
    assert!(
        Sources::off_subscription(&s, "bugs"),
        "the credit rests an hour"
    );
    s.antigravity_until = Ok(Some(Timestamp::now().as_second() + 3600));
    assert!(
        !Sources::off_subscription(&s, "bugs"),
        "both rest: the subscription"
    );
}

#[test]
fn a_resting_antigravity_puts_the_lane_on_the_subscription() {
    let mut s = Settings {
        antigravity_on: true,
        ..Settings::default()
    };
    assert!(Sources::off_subscription(&s, "bugs"));
    s.antigravity_until = Ok(Some(Timestamp::now().as_second() + 3600));
    assert!(!Sources::off_subscription(&s, "bugs"));
}

#[test]
fn a_step_whose_pool_agy_does_not_list_is_never_on_antigravity() {
    let only_gemini = serde_json::json!({
        "at": 1, "err": "",
        "models": [{"value": "gemini-4-neon", "name": "Gemini 4 Neon", "efforts": ["low"]}]
    })
    .to_string();
    let mut s = Settings {
        antigravity_on: true,
        agy: agy::cached(Some(&only_gemini)),
        ..Settings::default()
    };
    with_orders(
        &mut s,
        &[
            Step::Agy(Pool::Claude, Way::Subscription),
            Step::Subscription,
        ],
    );
    assert!(!Sources::off_subscription(&s, "bugs"));
    with_orders(&mut s, &[GEMINI, Step::Subscription]);
    assert!(Sources::off_subscription(&s, "bugs"));
}

#[test]
fn on_agy_respects_excluded_api_and_antigravity_models() {
    let mut s = Settings {
        antigravity_on: true,
        api_credit: true,
        ..Settings::default()
    };
    with_orders(&mut s, &[Step::Api, GEMINI, Step::Subscription]);
    s.orders
        .excluded
        .insert("api".into(), vec!["opus".into(), "sonnet".into()]);
    assert!(
        Sources::off_subscription(&s, "bugs"),
        "opus and sonnet are excluded on the credit: both stages land on Antigravity"
    );
    s.api_credit = false;
    s.orders
        .excluded
        .insert("antigravity".into(), vec!["gemini-4-neon".into()]);
    assert!(
        !Sources::off_subscription(&s, "bugs"),
        "Antigravity excludes Neon: both stages fall to the subscription"
    );
}

#[test]
fn the_antigravity_row_says_that_it_rests_and_why() {
    let ahead = Timestamp::now().as_second() + 3600;
    let mut s = read(true, ahead);
    let when = Sources::back(&s, "").unwrap();
    s.antigravity_why = "billing".into();
    assert_eq!(
        Sources::key_note(&s),
        Some(format!("Refused, billing, back {when}"))
    );
    s.antigravity_why = String::new();
    assert_eq!(Sources::key_note(&s), Some(format!("Refused, back {when}")));
    assert_eq!(
        Sources::key_note(&read(true, ahead - 7200)),
        None,
        "a time gone"
    );
}

#[test]
fn an_api_source_with_no_key_in_the_keychain_has_its_own_line() {
    let mut s = read(true, 0);
    s.agy.keys = Keys::default();
    assert_eq!(
        Sources::no_key_notes(&s),
        [
            "Claude API, no key in the keychain",
            "Gemini API, no key in the keychain"
        ]
    );
    s.agy.keys.gemini = true;
    assert_eq!(
        Sources::no_key_notes(&s),
        ["Claude API, no key in the keychain"]
    );
    s.agy.keys = Keys::ALL;
    assert_eq!(Sources::no_key_notes(&s), Vec::<String>::new());
    s.agy.keys = Keys::default();
    s.antigravity_on = false;
    assert_eq!(Sources::no_key_notes(&s), Vec::<String>::new(), "it is off");
}

#[test]
fn a_missing_gemini_key_puts_the_lane_on_the_subscription() {
    let mut s = Settings {
        antigravity_on: true,
        ..Settings::default()
    };
    with_orders(
        &mut s,
        &[Step::Agy(Pool::Gemini, Way::Api), Step::Subscription],
    );
    s.agy.keys = Keys::ALL;
    assert!(Sources::off_subscription(&s, "bugs"));
    s.agy.keys.gemini = false;
    assert!(!Sources::off_subscription(&s, "bugs"));
}

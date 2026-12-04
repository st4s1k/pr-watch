use super::*;
use crate::reader::agy::{self, Keys};
use crate::reader::settings::Rest;
use crate::reader::sources::{Pool, Way};

const GEMINI: Step = Step::Agy(Pool::Gemini, Way::Subscription);

fn rest(s: &mut Settings, step: Step, until: i64, why: &str) {
    s.rests.insert(
        step.word().into(),
        Rest {
            until: Ok(Some(until).filter(|u| *u != 0)),
            why: why.into(),
        },
    );
}

fn rest_all(s: &mut Settings, until: i64) {
    for step in Step::AGY {
        rest(s, step, until, "");
    }
}

fn read(on: bool, until: i64) -> Settings {
    let mut s = Settings {
        antigravity_on: on,
        api_credit: true,
        ..Settings::default()
    };
    rest_all(&mut s, until);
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
    rest_all(&mut s, Timestamp::now().as_second() + 3600);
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
    rest_all(&mut s, Timestamp::now().as_second() + 3600);
    assert!(!Sources::off_subscription(&s, "bugs"));
}

#[test]
fn a_step_is_judged_by_its_own_sources_rest() {
    let ahead = Timestamp::now().as_second() + 3600;
    let mut s = Settings {
        antigravity_on: true,
        agy: agy::AgyCatalog::fallback("test"),
        ..Settings::default()
    };
    let lane = s.lanes.get_mut("bugs").unwrap();
    lane.plan.model = Ok("opus".into());
    lane.build.model = Ok("opus".into());
    with_orders(
        &mut s,
        &[
            Step::Agy(Pool::Claude, Way::Subscription),
            Step::Subscription,
        ],
    );
    rest(&mut s, Step::Agy(Pool::Gemini, Way::Api), ahead, "billing");
    rest(&mut s, GEMINI, ahead, "");
    assert!(
        Sources::off_subscription(&s, "bugs"),
        "the Gemini rests do not stop the Claude subscription step"
    );
    rest(
        &mut s,
        Step::Agy(Pool::Claude, Way::Subscription),
        ahead,
        "",
    );
    assert!(
        !Sources::off_subscription(&s, "bugs"),
        "its own rest stops it"
    );
    with_orders(
        &mut s,
        &[GEMINI, Step::Agy(Pool::Claude, Way::Subscription)],
    );
    rest(&mut s, GEMINI, 0, "");
    assert!(
        Sources::off_subscription(&s, "bugs"),
        "the Gemini step runs again, the Claude one still rests"
    );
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
fn the_antigravity_row_says_which_sources_rest_one_line_each_and_why() {
    let ahead = Timestamp::now().as_second() + 3600;
    let mut s = Settings {
        antigravity_on: true,
        ..Settings::default()
    };
    assert!(Sources::rest_notes(&s).is_empty(), "no source rests");
    rest(
        &mut s,
        Step::Agy(Pool::Claude, Way::Subscription),
        ahead,
        "billing",
    );
    let when = Sources::back(&s, "").unwrap();
    assert_eq!(
        Sources::rest_notes(&s),
        [format!("Claude subscription refused, billing, back {when}")]
    );
    rest(
        &mut s,
        Step::Agy(Pool::Gemini, Way::Api),
        ahead + 60,
        "rate limit",
    );
    let later = When::back(ahead + 60, Timestamp::now(), &TimeZone::system(), "").unwrap();
    assert_eq!(
        Sources::rest_notes(&s),
        [
            format!("Claude subscription refused, billing, back {when}"),
            format!("Gemini API refused, rate limit, back {later}")
        ],
        "one line each, the others have none"
    );
    rest(&mut s, Step::Agy(Pool::Gemini, Way::Api), ahead + 60, "");
    assert_eq!(
        Sources::rest_notes(&s)[1],
        format!("Gemini API refused, back {later}"),
        "back stands alone when no reason is known"
    );
    assert!(
        Sources::rest_notes(&read(true, ahead - 7200)).is_empty(),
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

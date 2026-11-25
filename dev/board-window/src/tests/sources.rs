use super::*;
use crate::session::pool::Pool;

/// Antigravity's pools all rest while the pool's wait is ahead: the orders of these tests have no other pool
fn read(on: bool, until: i64) -> Settings {
    let rests = until > Timestamp::now().as_second();
    let mut s = Settings {
        antigravity_on: on,
        api_credit: true,
        antigravity_until: Ok(Some(until).filter(|u| *u != 0)),
        ..Settings::default()
    };
    s.orders.plan = s.orders.build.clone();
    if rests {
        s.pools_open.clear();
    }
    s.lanes.get_mut("tools").unwrap().source = Ok(Source::Antigravity);
    s
}

/// Orders of the Argon pool, then Neon's, then the subscription, for the plan and the build
fn on_neon(open: &[Pool]) -> Settings {
    let order = vec![
        Step::Agy("gemini-4-argon".into()),
        Step::Agy("gemini-4-neon".into()),
        Step::Subscription,
    ];
    let orders = crate::reader::sources::Orders {
        plan: order.clone(),
        build: order,
        ..crate::reader::sources::Orders::defaults()
    };
    let mut s = Settings {
        antigravity_on: true,
        orders,
        ..Settings::default()
    };
    s.pools_open = open.to_vec();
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
    let week = Timestamp::now().as_second() + 6 * 86_400; // a week's wait is never today's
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
        "its Order pick starts on the credit, which is on"
    );
}

#[test]
fn a_low_argon_pool_is_skipped_but_antigravity_still_runs() {
    let mut s = on_neon(&[Pool::Gemini]);
    s.orders.build = vec![Step::Agy("gemini-4-argon".into()), Step::Subscription];
    s.lanes.get_mut("tools").unwrap().source = Ok(Source::Antigravity);
    assert!(
        !Sources::off_subscription(&s, "tools"),
        "its Argon pool is skipped, so the session runs on the subscription"
    );
    assert_eq!(
        Sources::hover(&s, "tools").is_some(),
        false,
        "no wait of Antigravity is ahead: no hover"
    );
    assert_eq!(
        Sources::back(&s, ""),
        None,
        "the card does not say Antigravity is out of quota"
    );
}

#[test]
fn an_order_lane_is_on_antigravity_when_its_first_ready_step_is() {
    let mut s = Settings {
        antigravity_on: true,
        api_credit: true,
        ..Settings::default()
    };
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
        "Neon is next in both orders"
    );
    s.used_up = Ok(Some(Timestamp::now().as_second()));
    s.api_credit = true;
    assert!(
        Sources::off_subscription(&s, "bugs"),
        "the credit rests an hour"
    );
    s.pools_open.clear();
    assert!(
        !Sources::off_subscription(&s, "bugs"),
        "both rest: the subscription"
    );
}

#[test]
fn a_neon_pool_under_one_percent_is_skipped_like_the_session_does() {
    let mut s = Settings {
        antigravity_on: true,
        ..Settings::default()
    };
    s.orders.plan = s.orders.build.clone();
    assert!(Sources::off_subscription(&s, "bugs"));
    s.pools_open = vec![Pool::Argon];
    assert!(!Sources::off_subscription(&s, "bugs"));
}

#[test]
fn a_lane_runs_on_neon_while_the_argon_pool_rests() {
    let mut s = on_neon(&[Pool::Gemini]); // the Argon pool rests (its wait file), Neon's pool is fine
    s.antigravity_until = Ok(Some(Timestamp::now().as_second() + 3600));
    assert!(
        Sources::off_subscription(&s, "bugs"),
        "the first ready step is Neon's: the gate does not hold the lane"
    );
    assert!(Sources::off_subscription(&s, "tools"));
}

#[test]
fn a_lane_is_off_antigravity_while_neon_is_under_ten_percent() {
    let mut s = on_neon(&[Pool::Argon]); // Neon's pool is not open: the chain falls to the subscription
    s.orders.plan = vec![Step::Agy("gemini-4-neon".into()), Step::Subscription];
    s.orders.build = s.orders.plan.clone();
    assert!(!Sources::off_subscription(&s, "bugs"));
}

#[test]
fn an_orchestrator_step_is_never_on_antigravity() {
    let order = vec![
        Step::Agy("gemini-pro-orchestrator-g1-pro".into()),
        Step::Subscription,
    ];
    let orders = crate::reader::sources::Orders {
        plan: order.clone(),
        build: order,
        ..crate::reader::sources::Orders::defaults()
    };
    let s = Settings {
        antigravity_on: true,
        orders,
        pools_open: vec![],
        ..Settings::default()
    };
    assert!(!Sources::off_subscription(&s, "bugs"));
}

#[test]
fn on_agy_respects_excluded_api_and_antigravity_models() {
    let mut s = Settings {
        antigravity_on: true,
        api_credit: true,
        ..Settings::default()
    };
    s.orders.plan = s.orders.build.clone();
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

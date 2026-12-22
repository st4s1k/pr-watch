use jiff::tz::TimeZone;
use jiff::Timestamp;
use prw_dev::reader::settings::{Settings, Source, JOBS, LANES};
use prw_dev::reader::sources::Step;
use prw_dev::reader::when::When;
use prw_dev::sources::*;

fn source_of(step: Step) -> Source {
    match step {
        Step::Api => Source::Api,
        Step::Agy(..) => Source::Antigravity,
        Step::Subscription => Source::Subscription,
    }
}

fn runs_on(s: &Settings, stage: &str, pick: Source, base: &Base) -> Source {
    source_of(
        s.first_step_for(pick, stage, &base.0, &base.1, Timestamp::now())
            .0,
    )
}
use prw_dev::reader::agy::{self, Keys};
use prw_dev::reader::settings::Rest;
use prw_dev::reader::sources::{Pool, Way};
use prw_dev::session::masters::Masters;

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
        on: Masters::two(true, on),
        ..Settings::default()
    };
    rest_all(&mut s, until);
    s.lanes.get_mut("tools").unwrap().source = Ok(Source::Antigravity);
    s
}

fn rest_lines(s: &Settings) -> Vec<String> {
    Step::AGY
        .iter()
        .filter_map(|step| {
            let note = Sources::step_rest_note(s, *step)?;
            Some(format!("{} {note}", step.label()))
        })
        .collect()
}

fn no_key_lines(s: &Settings) -> Vec<String> {
    Step::AGY
        .iter()
        .filter_map(|step| {
            let why = Sources::step_no_key(s, *step)?;
            Some(format!("{}, {why}", step.label()))
        })
        .collect()
}

fn with_orders(s: &mut Settings, order: &[Step]) {
    s.orders.plan = order.to_vec();
    s.orders.build = order.to_vec();
    s.orders.mirror = false;
}

#[test]
fn the_hover_says_why_antigravity_does_not_run() {
    let ahead = Timestamp::now().as_second() + 3600;
    let when = Sources::back(&read(true, ahead), "").unwrap();
    assert_eq!(
        Sources::hover(&read(true, ahead), "tools"),
        Some(format!(
            "Your pick is Antigravity. It is out of quota, so this runner waits until {when}."
        ))
    );
    assert_eq!(
        Sources::hover(&read(false, 0), "tools").as_deref(),
        Some("Your pick is Antigravity. It is off for all, so this runner waits until you turn it on.")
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
        Some(format!(
            "Your pick is Antigravity. It is out of quota, so this runner waits until {date}."
        ))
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
        on: Masters::two(true, true),
        ..Settings::default()
    };
    s.orders.plan = vec![Step::Api, Step::Subscription];
    s.orders.build = vec![Step::Api, GEMINI, Step::Subscription];
    s.orders.mirror = false;
    assert!(
        Sources::off_subscription(&s, "bugs"),
        "the credit is the first step of both orders and runs: the Claude week is not asked"
    );
    s.on = Masters::two(false, s.on.any_agy());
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
    s.on = Masters::two(true, s.on.any_agy());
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
        on: Masters::two(false, true),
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
        on: Masters::two(false, true),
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
        on: Masters::two(false, true),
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
fn the_antigravity_row_says_which_sources_rest_one_line_each_and_why() {
    let ahead = Timestamp::now().as_second() + 3600;
    let mut s = Settings {
        on: Masters::two(false, true),
        ..Settings::default()
    };
    assert!(rest_lines(&s).is_empty(), "no source rests");
    rest(
        &mut s,
        Step::Agy(Pool::Claude, Way::Subscription),
        ahead,
        "billing",
    );
    let when = Sources::back(&s, "").unwrap();
    assert_eq!(
        rest_lines(&s),
        [format!(
            "Antigravity Claude subscription refused, billing, back {when}"
        )]
    );
    rest(
        &mut s,
        Step::Agy(Pool::Gemini, Way::Api),
        ahead + 60,
        "rate limit",
    );
    let later = When::back(ahead + 60, Timestamp::now(), &TimeZone::system(), "").unwrap();
    assert_eq!(
        rest_lines(&s),
        [
            format!("Antigravity Claude subscription refused, billing, back {when}"),
            format!("Antigravity Gemini API refused, rate limit, back {later}")
        ],
        "one line each, the others have none"
    );
    rest(&mut s, Step::Agy(Pool::Gemini, Way::Api), ahead + 60, "");
    assert_eq!(
        rest_lines(&s)[1],
        format!("Antigravity Gemini API refused, back {later}"),
        "back stands alone when no reason is known"
    );
    assert!(
        rest_lines(&read(true, ahead - 7200)).is_empty(),
        "a time gone"
    );
}

#[test]
fn an_api_source_with_no_key_in_the_keychain_has_its_own_line() {
    let mut s = read(true, 0);
    s.agy.keys = Keys::default();
    assert_eq!(
        no_key_lines(&s),
        [
            "Antigravity Claude API, no key in the keychain",
            "Antigravity Gemini API, no key in the keychain"
        ]
    );
    s.agy.keys.gemini = true;
    assert_eq!(
        no_key_lines(&s),
        ["Antigravity Claude API, no key in the keychain"]
    );
    s.agy.keys = Keys::ALL;
    assert_eq!(no_key_lines(&s), Vec::<String>::new());
    s.agy.keys = Keys::default();
    s.on = Masters::two(s.on.is_on(Step::Api), false);
    assert_eq!(no_key_lines(&s), Vec::<String>::new(), "it is off");
}

#[test]
fn a_missing_gemini_key_puts_the_lane_on_the_subscription() {
    let mut s = Settings {
        on: Masters::two(false, true),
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

#[test]
fn in_use_agrees_with_runs_on_and_notes_describe_every_step() {
    let ahead = Timestamp::now().as_second() + 3600;
    let csub = Step::Agy(Pool::Claude, Way::Subscription);
    let capi = Step::Agy(Pool::Claude, Way::Api);
    let gapi = Step::Agy(Pool::Gemini, Way::Api);

    let mut s = Settings {
        on: Masters::two(true, true),
        ..Settings::default()
    };
    s.agy.keys = Keys::ALL;
    let check = |s: &Settings, want_step: Step, want_source: Source| {
        assert_eq!(Sources::in_use(s), want_step);
        let base = Sources::stage_settings(s, "", "build");
        assert_eq!(runs_on(s, "build", Source::Order, &base), want_source);
    };

    check(&s, csub, Source::Antigravity);
    rest(&mut s, csub, ahead, "billing");
    check(&s, GEMINI, Source::Antigravity);

    let when = Sources::step_back(&s, csub, "").unwrap();
    assert_eq!(Sources::note_of(&s, GEMINI).as_deref(), Some("in use"));
    assert_eq!(
        Sources::note_of(&s, csub).as_deref(),
        Some(format!("refused, billing, back {when}").as_str())
    );
    assert_eq!(Sources::note_of(&s, Step::Subscription), None);
    assert_eq!(Sources::note_of(&s, Step::Api), None);

    s.agy.keys.gemini = false;
    assert_eq!(
        Sources::note_of(&s, gapi).as_deref(),
        Some("no key in the keychain")
    );
    assert_eq!(Sources::note_of(&s, capi), None);

    s.orders.build = vec![Step::Api, Step::Subscription];

    s.orders.mirror = false;
    check(&s, Step::Api, Source::Api);
    s.on = Masters::two(false, s.on.any_agy());
    check(&s, Step::Subscription, Source::Subscription);
    assert_eq!(Sources::note_of(&s, Step::Api).as_deref(), Some("off"));
    assert_eq!(
        Sources::note_of(&s, Step::Subscription).as_deref(),
        Some("in use")
    );

    s.orders.build = vec![csub, GEMINI, Step::Subscription, Step::Api];

    s.orders.mirror = false;
    s.on = Masters::two(s.on.is_on(Step::Api), false);
    s.rests.clear();
    check(&s, Step::Subscription, Source::Subscription);
    assert_eq!(Sources::note_of(&s, csub).as_deref(), Some("off"));
    assert_eq!(Sources::note_of(&s, GEMINI).as_deref(), Some("off"));
    assert_eq!(Sources::note_of(&s, Step::Api).as_deref(), Some("off"));
}

#[test]
fn builds_label_and_hover_follow_in_use_and_list_each_lane_and_job() {
    let agy_claude = Step::Agy(Pool::Claude, Way::Subscription);
    let mut s = Settings {
        on: Masters::two(false, true),
        ..Settings::default()
    };
    s.orders.plan = vec![agy_claude, Step::Subscription];
    s.orders.build = vec![agy_claude, Step::Subscription];
    s.orders.mirror = false;
    assert_eq!(Sources::builds_label(&s), "Builds: Antigravity Claude");

    let hover = Sources::builds_hover(&s);
    assert_eq!(hover.len(), LANES.len() + JOBS.len());
    assert!(
        hover.contains(&"app: Antigravity Claude".to_string()),
        "{hover:?}"
    );
    assert!(
        hover.contains(&"Dig: Antigravity Claude".to_string()),
        "{hover:?}"
    );
    assert!(
        hover.contains(&"Groom: Antigravity Claude".to_string()),
        "{hover:?}"
    );

    s.jobs.get_mut("groom").unwrap().source = Ok(Source::Subscription);
    let hover = Sources::builds_hover(&s);
    assert!(
        hover.contains(&"Groom: Claude subscription".to_string()),
        "{hover:?}"
    );
    assert!(
        hover.contains(&"Dig: Antigravity Claude".to_string()),
        "{hover:?}"
    );

    s.orders.build = vec![Step::Subscription, agy_claude];

    s.orders.mirror = false;
    assert_eq!(Sources::builds_label(&s), "Builds: Claude subscription");
}

fn order_with_gemini() -> Settings {
    let mut s = Settings {
        on: Masters::two(false, true),
        ..Settings::default()
    };
    with_orders(&mut s, &[Step::Subscription, GEMINI]);
    s
}

#[test]
fn the_source_in_use_is_the_one_that_runs_when_the_claude_week_is_full() {
    let mut s = order_with_gemini();
    assert_eq!(Sources::in_use(&s), Step::Subscription);
    s.held.week_full = true;
    assert_eq!(Sources::in_use(&s), GEMINI);
    assert!(
        !Sources::off_subscription(&s, "bugs"),
        "the gate's own check ignores the week"
    );
}

#[test]
fn the_source_in_use_is_the_one_that_runs_when_the_gate_has_no_room() {
    use prw_dev::reader::settings::HeldPool;
    let mut s = order_with_gemini();
    s.orders.gate_fallback = true;
    s.held.pools = vec![HeldPool {
        step: Step::Subscription,
        goes_on: None,
    }];
    assert_eq!(Sources::in_use(&s), GEMINI);
    assert!(
        !Sources::off_subscription(&s, "bugs"),
        "the gate's own check ignores the hold"
    );
    with_orders(&mut s, &[Step::Subscription]);
    assert_eq!(
        Sources::in_use(&s),
        Step::Subscription,
        "no other step: it waits on the subscription"
    );
}

#[test]
fn a_pool_over_its_line_is_not_the_source_in_use() {
    use prw_dev::reader::settings::HeldPool;
    let agy_claude = Step::Agy(Pool::Claude, Way::Subscription);
    let mut s = Settings {
        on: Masters::two(false, true),
        ..Settings::default()
    };
    s.orders.gate_fallback = true;
    with_orders(&mut s, &[agy_claude, GEMINI, Step::Subscription]);
    assert_eq!(Sources::in_use(&s), agy_claude);
    s.held.pools = vec![HeldPool {
        step: agy_claude,
        goes_on: None,
    }];
    assert_eq!(Sources::in_use(&s), GEMINI);
}

#[test]
fn first_step_for_waits_on_paused_source_unless_gate_fallback_is_on() {
    use prw_dev::reader::settings::HeldPool;
    let agy_claude = Step::Agy(Pool::Claude, Way::Subscription);
    let mut s = Settings {
        on: Masters::two(false, true),
        ..Settings::default()
    };
    with_orders(&mut s, &[agy_claude, GEMINI, Step::Subscription]);
    s.held.pools = vec![HeldPool {
        step: agy_claude,
        goes_on: None,
    }];
    assert!(!s.orders.gate_fallback);
    assert_eq!(Sources::in_use(&s), agy_claude);
    s.orders.gate_fallback = true;
    assert_eq!(Sources::in_use(&s), GEMINI);
}

#[test]
fn gate_paused_note_shows_with_and_without_fallback() {
    use prw_dev::reader::settings::HeldPool;
    let agy_claude = Step::Agy(Pool::Claude, Way::Subscription);
    let future = Timestamp::now().as_second() + 3600;
    let mut s = Settings {
        on: Masters::two(false, true),
        ..Settings::default()
    };
    with_orders(&mut s, &[agy_claude, GEMINI, Step::Subscription]);

    s.held.pools = vec![HeldPool {
        step: agy_claude,
        goes_on: Some(future),
    }];
    assert_eq!(Sources::in_use(&s), agy_claude);
    let note = Sources::note_of(&s, agy_claude).expect("paused note");
    assert!(note.starts_with("gate paused, back "), "{note}");
    assert_eq!(Sources::note_of(&s, GEMINI), None);

    s.held.pools = vec![HeldPool {
        step: agy_claude,
        goes_on: None,
    }];
    assert_eq!(
        Sources::note_of(&s, agy_claude).as_deref(),
        Some("gate paused")
    );

    s.orders.gate_fallback = true;
    s.held.pools = vec![HeldPool {
        step: agy_claude,
        goes_on: Some(future),
    }];
    let note = Sources::note_of(&s, agy_claude).expect("paused note with fallback");
    assert!(note.starts_with("gate paused, back "), "{note}");
    assert_eq!(Sources::note_of(&s, GEMINI).as_deref(), Some("in use"));
}

#[test]
fn a_gate_wait_names_the_step_it_waits_on_never_the_api() {
    use prw_dev::reader::settings::HeldPool;
    let mut s = Settings {
        on: Masters::two(true, false),
        ..Settings::default()
    };
    with_orders(&mut s, &[Step::Subscription, Step::Api]);
    s.held.pools = vec![HeldPool {
        step: Step::Subscription,
        goes_on: None,
    }];
    assert_eq!(Sources::in_use(&s), Step::Subscription);
    s.held.pools.clear();
    s.held.week_full = true;
    assert_eq!(Sources::in_use(&s), Step::Api);
}

#[test]
fn off_words() {
    let mut s = Settings {
        on: Masters::SUBSCRIPTION.with(GEMINI, true),
        ..Settings::default()
    };
    with_orders(&mut s, &[GEMINI, Step::Subscription, Step::Api]);
    assert_eq!(Sources::note_of(&s, GEMINI).as_deref(), Some("in use"));
    assert_eq!(Sources::note_of(&s, Step::Subscription), None);
    assert_eq!(Sources::note_of(&s, Step::Api).as_deref(), Some("off"));
    let before = Step::Agy(Pool::Claude, Way::Subscription);
    assert_eq!(Sources::note_of(&s, before).as_deref(), Some("off"));

    s.on = Masters::NONE;
    assert_eq!(Sources::builds_label(&s), "Builds: no source on");
    assert!(Sources::builds_hover(&s)
        .iter()
        .all(|line| line.ends_with(": no source on")));
    let check = prw_dev::status::source_check(&s);
    assert_eq!(check.state, "no source on");
    assert!(matches!(check.tone, prw_ui::theme::Tone::Amber));

    s.on = Masters::NONE.with(Step::Api, true);
    assert_eq!(Sources::builds_label(&s), "Builds: Claude API credit");
    assert_ne!(prw_dev::status::source_check(&s).state, "no source on");

    s.on = Masters::SUBSCRIPTION.with(Step::Subscription, false);
    s.lanes.get_mut("tools").unwrap().source = Ok(Source::Subscription);
    assert_eq!(
        Sources::hover(&s, "tools").as_deref(),
        Some("Your pick is Claude subscription. It is off for all, so this runner waits until you turn it on.")
    );
    s.lanes.get_mut("tools").unwrap().source = Ok(Source::Api);
    assert_eq!(
        Sources::hover(&s, "tools").as_deref(),
        Some("Your pick is Claude API credit. It is off for all, so this runner waits until you turn it on.")
    );
}

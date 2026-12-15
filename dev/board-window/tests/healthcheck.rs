use jiff::civil::date;
use jiff::tz::TimeZone;
use prw_dev::cmds::healthcheck::{fresh, health_line, host_of, next_health};
use serde_json::{json, Map, Value};

fn at(h: i8, m: i8, s: i8) -> jiff::Zoned {
    date(2026, 10, 7)
        .at(h, m, s, 0)
        .to_zoned(TimeZone::UTC)
        .unwrap()
}

fn record(h: &prw_dev::cmds::healthcheck::Health) -> Map<String, Value> {
    match serde_json::to_value(h).unwrap() {
        Value::Object(o) => o,
        _ => unreachable!(),
    }
}

#[test]
fn green_then_red_since_the_first_red_check() {
    let green = next_health(&[], &Map::new(), &at(17, 32, 5));
    assert_eq!(
        serde_json::to_string(&green).unwrap(),
        r#"{"green":true,"at":"2026-10-07T17:32:05","failing":[],"red_since":null}"#
    );
    let red = next_health(&["GitHub"], &record(&green), &at(17, 32, 5));
    assert_eq!(
        serde_json::to_value(&red).unwrap(),
        json!({"green": false, "at": "2026-10-07T17:32:05", "failing": ["GitHub"], "red_since": "2026-10-07T17:32:05"})
    );
    let still = next_health(&["GitHub", "Claude's login"], &record(&red), &at(17, 40, 0));
    assert_eq!(
        (still.at.as_str(), still.red_since.as_deref()),
        ("2026-10-07T17:40:00", Some("2026-10-07T17:32:05"))
    );
    assert_eq!(
        next_health(&[], &record(&still), &at(17, 40, 0)).red_since,
        None
    );
    assert_eq!(
        health_line(&still),
        "red: GitHub, Claude's login not answering since 17:32"
    );
    assert_eq!(health_line(&green), "green");
}

#[test]
fn cached_n_uses_a_record_younger_than_n_seconds() {
    let h = record(&next_health(&[], &Map::new(), &at(17, 32, 5)));
    let start = at(17, 32, 5).timestamp().as_millisecond();
    assert!(fresh(&h, start + 89_000, 90.0, &TimeZone::UTC));
    assert!(!fresh(&h, start + 91_000, 90.0, &TimeZone::UTC));
    assert!(!fresh(&Map::new(), start, 90.0, &TimeZone::UTC));
}

#[test]
fn the_github_host_of_the_origin() {
    assert_eq!(
        host_of("git@github.example.com:owner/repo.git"),
        "github.example.com"
    );
    assert_eq!(host_of("https://github.com/owner/repo"), "github.com");
    assert_eq!(host_of("ssh://git@ghe.corp:22/owner/repo"), "ghe.corp");
    assert_eq!(host_of(""), "github.com");
}

#[test]
fn antigravity_only_health_passes_and_reports_failing_provider() {
    use prw_dev::cmds::healthcheck::{evaluate, ProviderHealth};

    assert_eq!(
        evaluate(
            true,
            &[
                ProviderHealth {
                    name: "Claude",
                    installed: false,
                    network_ok: false,
                    logged_in: false,
                },
                ProviderHealth {
                    name: "Antigravity",
                    installed: true,
                    network_ok: true,
                    logged_in: true,
                },
            ],
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        evaluate(
            true,
            &[
                ProviderHealth {
                    name: "Claude",
                    installed: false,
                    network_ok: true,
                    logged_in: false,
                },
                ProviderHealth {
                    name: "Antigravity",
                    installed: true,
                    network_ok: true,
                    logged_in: false,
                },
            ],
        ),
        vec!["Antigravity's login"]
    );
    assert_eq!(
        evaluate(
            true,
            &[
                ProviderHealth {
                    name: "Claude",
                    installed: true,
                    network_ok: false,
                    logged_in: false,
                },
                ProviderHealth {
                    name: "Antigravity",
                    installed: false,
                    network_ok: true,
                    logged_in: false,
                },
            ],
        ),
        vec!["Claude's servers", "Claude's login"]
    );
}

#[test]
fn both_installed_stays_green_when_one_is_healthy_and_fails_when_neither_is_installed() {
    use prw_dev::cmds::healthcheck::{evaluate, ProviderHealth};

    assert_eq!(
        evaluate(
            true,
            &[
                ProviderHealth {
                    name: "Claude",
                    installed: true,
                    network_ok: false,
                    logged_in: false,
                },
                ProviderHealth {
                    name: "Antigravity",
                    installed: true,
                    network_ok: true,
                    logged_in: true,
                },
            ],
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        evaluate(
            true,
            &[
                ProviderHealth {
                    name: "Claude",
                    installed: true,
                    network_ok: true,
                    logged_in: false,
                },
                ProviderHealth {
                    name: "Antigravity",
                    installed: true,
                    network_ok: false,
                    logged_in: true,
                },
            ],
        ),
        vec!["Claude's login", "Antigravity's servers"]
    );
    assert_eq!(
        evaluate(
            true,
            &[
                ProviderHealth {
                    name: "Claude",
                    installed: false,
                    network_ok: true,
                    logged_in: true,
                },
                ProviderHealth {
                    name: "Antigravity",
                    installed: false,
                    network_ok: true,
                    logged_in: true,
                },
            ],
        ),
        vec!["no provider"]
    );
    assert_eq!(evaluate(true, &[]), vec!["no provider"]);
}

#[test]
fn a_green_login_is_not_probed_again_for_ten_minutes() {
    use prw_dev::cmds::healthcheck::green_login;

    let unprobed = || panic!("probed a login that was green");
    assert_eq!(green_login(Some(1000), 1000, unprobed), Some(1000));
    assert_eq!(green_login(Some(1000), 1599, unprobed), Some(1000));
}

#[test]
fn a_red_uncached_or_expired_login_is_probed_at_once() {
    use prw_dev::cmds::healthcheck::green_login;

    assert_eq!(green_login(None, 1000, || true), Some(1000));
    assert_eq!(green_login(None, 1030, || false), None);
    assert_eq!(green_login(Some(1000), 1600, || true), Some(1600));
    assert_eq!(green_login(Some(1000), 1600, || false), None);
    assert_eq!(green_login(Some(1000), 999, || false), None);
}

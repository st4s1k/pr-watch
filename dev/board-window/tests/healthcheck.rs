// The health check's verdict (prw-dev run health-check, cmds/healthcheck.rs): green only when all three answer, red since the
// first check that found it red (kept while it stays red), the cached record used while it is young enough, its one line, and
// the GitHub host read from the clone's origin. Made-up records only: no call goes to the network.
use jiff::civil::date;
use jiff::tz::TimeZone;
use prw_dev::cmds::healthcheck::{fresh, health_line, host_of, next_health};
use serde_json::{json, Map, Value};

fn at(h: u8, m: u8, s: u8) -> jiff::Zoned {
    date(2026, 10, 7)
        .at(h as i8, m as i8, s as i8, 0)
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
    assert!(!fresh(&Map::new(), start, 90.0, &TimeZone::UTC)); // none written: checked now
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

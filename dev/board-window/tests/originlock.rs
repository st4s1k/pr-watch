// The build lock on origin, read by the window from state/origin-lock.json (the file src/control/originlock.rs writes): no file
// is none held, a lock not renewed for 30 min is free, offline is read before that age, and a file that is no JSON is red.
mod common;
use common::Tools;
use prw_dev::reader::originlock::{self, BuildLock};
use prw_dev::reader::Kept;
use serde_json::json;

const NOW: i64 = 1_793_000_000;

fn read(name: &str, file: Option<&str>) -> Result<BuildLock, String> {
    let t = Tools::new(name);
    if let Some(text) = file {
        t.file("state/origin-lock.json", text);
    }
    originlock::read(&mut Kept::default(), &t.path().join("state"), NOW)
        .map_err(|why| why.to_string())
}

fn lock(host: &str, mine: bool, offline: bool, renewed: i64) -> String {
    json!({"host": host, "since": "2026-10-31T12:02:00Z", "mine": mine, "offline": offline, "renewed": renewed}).to_string()
}

#[test]
fn another_mac_holds_it_with_its_host_and_its_time() {
    let file = lock("Studio Mac", false, false, NOW - 60);
    let other = BuildLock::Other {
        host: "Studio Mac".into(),
        since: "2026-10-31T12:02:00Z".into(),
    };
    assert_eq!(read("lock-other", Some(&file)), Ok(other));
}

#[test]
fn this_macs_lock_is_here() {
    let file = lock("This Mac", true, false, NOW - 60);
    assert_eq!(
        read("lock-mine", Some(&file)),
        Ok(BuildLock::Here {
            since: "2026-10-31T12:02:00Z".into()
        })
    );
}

#[test]
fn offline_is_read_before_the_age() {
    // a file made offline has renewed 0: it is old, and still no network
    assert_eq!(
        read("lock-offline", Some(&lock("", false, true, 0))),
        Ok(BuildLock::NoNetwork { mine: false })
    );
    assert_eq!(
        read(
            "lock-offline-mine",
            Some(&lock("This Mac", true, true, NOW - 4000))
        ),
        Ok(BuildLock::NoNetwork { mine: true })
    );
}

#[test]
fn no_file_is_none_held() {
    assert_eq!(read("lock-none", None), Ok(BuildLock::NoneHeld));
}

#[test]
fn a_lock_not_renewed_for_30_minutes_is_free() {
    let late = |ago| {
        read(
            "lock-old",
            Some(&lock("Studio Mac", false, false, NOW - ago)),
        )
    };
    assert_eq!(late(31 * 60), Ok(BuildLock::NoneHeld));
    assert_eq!(late(30 * 60), Ok(BuildLock::NoneHeld));
    assert!(matches!(late(30 * 60 - 1), Ok(BuildLock::Other { .. })));
    // this Mac's own lock goes the same way
    assert_eq!(
        read(
            "lock-old-mine",
            Some(&lock("This Mac", true, false, NOW - 31 * 60))
        ),
        Ok(BuildLock::NoneHeld)
    );
}

#[test]
fn a_file_that_is_no_json_is_red_not_none_held() {
    let why = read("lock-broken", Some("{not json")).unwrap_err();
    assert!(why.contains("origin-lock.json"), "{why}");
}

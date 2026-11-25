// The waits before a session starts (src/session/waits.rs) on a made-up world: a Pause holds a start and is said once, a red
// health check and a ticket session that waits for the Mac are waits by a rule, Stop now holds unless a lock is held, a login
// failure waits for its probe, and the runner's stop or the item's end ends a wait. Ported from the `ready` part of
// runner/ts/tests/waits.test.mjs, which stays for the loops' waits.ts.
#[path = "common/sessionkit.rs"]
mod sessionkit;
use prw_dev::session::waits::{Waits, PAUSED_WHY, STOP_WHY};
use sessionkit::{world, Fake};

const RESUMED: &str = "resumed: nothing paused, the health check is green";

/// `ready` with nothing that ends the wait but its stop
fn starts(w: &mut Fake, stop: &str, wait_only: bool) -> bool {
    Waits::ready(w, stop, "", "", wait_only, &mut || false)
}

#[test]
fn a_pause_holds_a_start_and_is_said_once() {
    let mut w = Fake {
        looks: [true, true, false].into(),
        ..world(&[])
    };
    assert!(starts(&mut w, "", false));
    assert_eq!(w.said, [PAUSED_WHY, RESUMED]);
    assert_eq!(w.slept, [30, 30]);
    assert_eq!(w.waits, ["", ""]); // yours is a hold of its own, not a wait

    // a red health check is a wait by a rule, with its words; then a ticket session that waits for the Mac holds the start
    let mut red = Fake {
        red: [Some("red: GitHub not answering since 10:02"), None].into(),
        macs: [true, false].into(),
        ..world(&[])
    };
    assert!(starts(&mut red, "", false));
    let why = "paused: GitHub not answering since 10:02; goes on by itself when green";
    assert_eq!(red.said, [why, RESUMED]);
    assert_eq!(red.waits, [why, "PRJ-1 waits for the Mac since 13:17", ""]);
    assert_eq!(red.slept, [30, 10]); // the Mac is looked at every 10 s
}

#[test]
fn stop_now_holds_unless_a_lock_is_held() {
    let mut now = Fake {
        stopped: "2026-10-09T21:04:00 now\n",
        paused: true,
        ..world(&[])
    };
    assert_eq!(Waits::why_not(&mut now, ""), STOP_WHY); // before a Pause under it
    assert_eq!(Waits::why_not(&mut now, "/t/state/.ship.lock"), PAUSED_WHY); // a step that holds a lock goes on past the Stop: it finishes first
    let mut after = Fake {
        stopped: "2026-10-09T21:04:00 after\n",
        ..world(&[])
    };
    assert_eq!(Waits::why_not(&mut after, ""), ""); // after the current items: a session still starts

    // a login failure waits for its probe, at most every 5 min; a probe that fails is noted with its time
    let mut login = Fake {
        login: "17:32\n800\n".into(),
        ..world(&[])
    };
    assert_eq!(
        Waits::why_not(&mut login, ""),
        "login failed at 17:32, waiting"
    ); // probed 200 s ago
    assert_eq!(login.login, "17:32\n800\n");
    login.login = "17:32\n600\n".into();
    assert_eq!(
        Waits::login_why(&mut login),
        "login failed at 17:32, waiting"
    );
    assert_eq!(login.login, "17:32\n1000\n");
}

#[test]
fn the_over_and_the_stop_end_a_wait() {
    // its stop while it waits ends the wait, and the wait leaves the holds
    let mut w = Fake {
        paused: true,
        came: |stop, slept| stop == "bugs" && slept > 0,
        ..world(&[])
    };
    assert!(!starts(&mut w, "bugs", true));
    assert_eq!(
        (
            w.slept.clone(),
            w.said.clone(),
            w.waits.last().map(String::as_str)
        ),
        (vec![30], vec![PAUSED_WHY.to_string()], Some(""))
    );
    // a stop already there: no start, unless the stop ends a wait only
    let mut there = Fake {
        came: |stop, _| stop == "bugs",
        ..world(&[])
    };
    assert!(starts(&mut there, "bugs", true));
    assert!(!starts(&mut there, "bugs", false));
    assert!(there.slept.is_empty());
    // the item ended meanwhile: looked at before each start
    let mut looks = 0;
    let mut over = || {
        looks += 1;
        looks > 1
    };
    let mut held = Fake {
        paused: true,
        ..world(&[])
    };
    assert!(!Waits::ready(&mut held, "", "", "", true, &mut over));
    assert_eq!(held.slept, [30]);
}

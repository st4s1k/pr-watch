use crate::common::traced;
use crate::sessionkit;
use prw_dev::reader::settings::Source;
use prw_dev::session::waits::{Ready, PAUSED_WHY, STOP_WHY};
use prw_dev::session::Opts;
use prw_dev::watchdog::pressure::CROWDED_WHY;
use sessionkit::{
    answered, neon_order, run_session, waits_login_why, waits_ready, waits_start, waits_why_not,
    world, Fake, HoldFlags,
};

const RESUMED: &str = "resumed: nothing paused, the health check is green";
const HELD: &str = "/t/state/.ship.lock";
const NO_WAIT: &str = "the lock's holder does not wait";

fn paused() -> Fake {
    Fake {
        hold: HoldFlags {
            paused: true,
            ..HoldFlags::default()
        },
        came: |_, slept| slept >= 3,
        ..world(&[answered("READY")])
    }
}

fn holder_start(w: &mut Fake) -> Ready {
    waits_start(w, "x", HELD, "", true, &mut || false)
}

fn said_once(w: &Fake, reason: &str) {
    let lines: Vec<&String> = w
        .said
        .iter()
        .filter(|l| l.contains(reason) && l.ends_with(NO_WAIT))
        .collect();
    assert_eq!(lines.len(), 1, "{:?}", w.said);
}

fn starts(w: &mut Fake, stop: &str, wait_only: bool) -> bool {
    waits_ready(w, stop, "", "", wait_only, &mut || false)
}

#[test]
fn a_crowded_mac_holds_a_start_under_its_own_words() {
    let mut w = Fake {
        hold: HoldFlags {
            crowded: [true, true].into(),
            ..HoldFlags::default()
        },
        ..world(&[])
    };
    assert!(starts(&mut w, "", false));
    assert_eq!(w.said, [CROWDED_WHY, RESUMED]);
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
    assert_eq!(w.waits, ["", ""]);

    let mut red = Fake {
        red: [Some("red: GitHub not answering since 10:02"), None].into(),
        macs: [true, false].into(),
        ..world(&[])
    };
    assert!(starts(&mut red, "", false));
    let why = "paused: GitHub not answering since 10:02; goes on by itself when green";
    assert_eq!(red.said, [why, RESUMED]);
    assert_eq!(red.waits, [why, "PRJ-1 waits for the Mac since 13:17", ""]);
    assert_eq!(red.slept, [30, 10]);
}

#[test]
fn stop_now_holds_unless_a_lock_is_held() {
    let mut now = Fake {
        stopped: "2026-10-09T21:04:00 now\n",
        hold: HoldFlags {
            paused: true,
            ..HoldFlags::default()
        },
        ..world(&[])
    };
    assert_eq!(waits_why_not(&mut now, ""), STOP_WHY);
    assert_eq!(waits_why_not(&mut now, "/t/state/.ship.lock"), PAUSED_WHY);
    let mut after = Fake {
        stopped: "2026-10-09T21:04:00 after\n",
        ..world(&[])
    };
    assert_eq!(waits_why_not(&mut after, ""), "");

    let mut login = Fake {
        login: "17:32\n800\n".into(),
        ..world(&[])
    };
    assert_eq!(
        waits_why_not(&mut login, ""),
        "login failed at 17:32, waiting"
    );
    assert_eq!(login.login, "17:32\n800\n");
    login.login = "17:32\n600\n".into();
    assert_eq!(
        waits_login_why(&mut login),
        "login failed at 17:32, waiting"
    );
    assert_eq!(login.login, "17:32\n1000\n");
}

#[test]
fn a_pause_does_not_hold_the_locks_holder() {
    let mut w = paused();
    assert_eq!(holder_start(&mut w), Ready::HolderGoesOn);
    assert_eq!(w.slept, Vec::<u64>::new());
    said_once(&w, PAUSED_WHY);
    assert_eq!(w.waits.last().map(String::as_str), Some(""));
}

#[test]
fn a_ticket_waiting_for_the_mac_does_not_hold_the_locks_holder() {
    let mut w = Fake {
        macs: [true, true].into(),
        ..world(&[])
    };
    assert_eq!(holder_start(&mut w), Ready::HolderGoesOn);
    assert_eq!(w.slept, Vec::<u64>::new());
    said_once(&w, "PRJ-1 waits for the Mac since 13:17");
}

#[test]
fn a_red_health_check_does_not_hold_the_locks_holder() {
    let mut w = Fake {
        red: [Some("red: main is red")].into(),
        ..world(&[])
    };
    assert_eq!(holder_start(&mut w), Ready::HolderGoesOn);
    assert_eq!(w.slept, Vec::<u64>::new());
    said_once(&w, "main is red");
}

#[test]
fn the_locks_holder_starts_when_nothing_holds() {
    let mut w = world(&[]);
    assert_eq!(holder_start(&mut w), Ready::Go { waited: false });
    assert_eq!(w.said, Vec::<String>::new());
    assert_eq!(w.slept, Vec::<u64>::new());
}

#[test]
fn a_pause_still_holds_a_session_without_a_lock() {
    let mut w = paused();
    let end = run_session(&mut w, "Do it.", "rebase", Opts::default());
    assert!(end.stopped && !end.waits(), "{}", end.result);
    assert_eq!(w.slept, [30, 30, 30]);
    assert!(w.calls.is_empty());
    assert_eq!(
        w.said,
        [
            PAUSED_WHY,
            "  rebase session: not started again, the runner's STOP came while it waited"
        ]
    );
}

#[test]
fn a_paused_session_of_the_locks_holder_ends_as_waiting_for_a_source() {
    let mut w = Fake {
        held: HELD,
        ..paused()
    };
    let end = run_session(&mut w, "Do it.", "rebase", Opts::default());
    assert!(end.waits() && !end.stopped, "{}", end.result);
    assert!(w.calls.is_empty() && w.slept.is_empty(), "{:?}", w.slept);
    assert!(
        !w.said.iter().any(|l| l.contains("STOP came")),
        "{:?}",
        w.said
    );
    said_once(&w, PAUSED_WHY);
}

#[test]
fn the_over_and_the_stop_end_a_wait() {
    let mut w = Fake {
        hold: HoldFlags {
            paused: true,
            ..HoldFlags::default()
        },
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
    let mut there = Fake {
        came: |stop, _| stop == "bugs",
        ..world(&[])
    };
    assert!(starts(&mut there, "bugs", true));
    assert!(!starts(&mut there, "bugs", false));
    assert_eq!(there.slept, Vec::<u64>::new());
    let mut looks = 0;
    let mut over = || {
        looks += 1;
        looks > 1
    };
    let mut held = Fake {
        hold: HoldFlags {
            paused: true,
            ..HoldFlags::default()
        },
        ..world(&[])
    };
    assert!(!waits_ready(&mut held, "", "", "", true, &mut over));
    assert_eq!(held.slept, [30]);
}

#[test]
fn a_room_wait_writes_a_wait_span() {
    let mut w = Fake {
        pick: Some(Source::Order),
        order: Some(neon_order()),
        agy: true,
        hold: HoldFlags {
            resting: true,
            ..HoldFlags::default()
        },
        no_room: true,
        refill: 3,
        ..world(&[answered("READY abc1234 build\n")])
    };
    let (_, lines) = traced("room-wait", || {
        run_session(&mut w, "Do it.", "build", Opts::default())
    });
    let named = |name: &str| {
        lines
            .iter()
            .filter(|line| line.name == name)
            .collect::<Vec<_>>()
    };
    let (waits, sessions) = (named("wait"), named("session"));
    let ([wait], [session]) = (waits.as_slice(), sessions.as_slice()) else {
        panic!("{lines:?}")
    };
    assert_eq!(wait.fields["for"], "room");
    assert_eq!(wait.fields["what"], "build");
    assert_eq!(wait.parent.as_ref(), Some(&session.id));
}

#[test]
fn pause_and_health_red_emit_wait_paused_child_span() {
    let mut w = Fake {
        red: [Some("red: GitHub not answering since 10:02"), None].into(),
        ..world(&[])
    };
    let (ok, lines) = traced("pause-wait", || {
        let session = tracing::info_span!(target: "prw_test", "session", stage = "build");
        session.in_scope(|| starts(&mut w, "", false))
    });
    assert!(ok);
    let [wait, session] = lines.as_slice() else {
        panic!("{lines:?}")
    };
    assert_eq!(wait.name, "wait");
    assert_eq!(wait.fields["for"], "paused");
    assert_eq!(wait.parent.as_ref(), Some(&session.id));
}

#[test]
fn ready_reports_whether_it_waited() {
    let mut clear = world(&[]);
    assert_eq!(
        waits_start(&mut clear, "", "", "", false, &mut || false),
        Ready::Go { waited: false }
    );

    let mut paused = Fake {
        red: [Some("red: main is red"), None].into(),
        ..world(&[])
    };
    assert_eq!(
        waits_start(&mut paused, "", "", "", false, &mut || false),
        Ready::Go { waited: true }
    );
}

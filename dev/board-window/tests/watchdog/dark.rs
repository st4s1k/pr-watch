use prw_dev::watchdog::dark::Dark;

const AWAKE: &str =
    "Current System Capabilities are: CPU Graphics Audio Network\nCurrent Power State: 4\n";
const DARK: &str = "Current System Capabilities are: CPU Disk Network\nCurrent Power State: 4\n";

#[test]
fn dark_wake_is_a_pmset_line_with_no_graphics() {
    assert!(Dark::in_pmset(DARK));
    assert!(!Dark::in_pmset(AWAKE));
    assert!(!Dark::in_pmset(""), "pmset failed: awake, as before");
}

#[test]
fn a_look_in_dark_wake_adds_its_awake_time_at_most_5_min() {
    let old = Some(Dark {
        at: 1000,
        slept: 600,
        dark: 120,
    });
    assert_eq!(
        Dark::next(old, 1060, 600, true),
        Dark {
            at: 1060,
            slept: 600,
            dark: 180
        }
    );
    assert_eq!(
        Dark::next(old, 1060, 600, false),
        Dark {
            at: 1060,
            slept: 600,
            dark: 120
        }
    );
    assert_eq!(
        Dark::next(old, 1100, 640, true),
        Dark {
            at: 1100,
            slept: 640,
            dark: 180
        },
        "40 s of it slept already"
    );
    assert_eq!(
        Dark::next(old, 4600, 600, true),
        Dark {
            at: 4600,
            slept: 600,
            dark: 420
        },
        "a doctor ran in that hour"
    );
    assert_eq!(
        Dark::next(old, 990, 600, true),
        Dark {
            at: 990,
            slept: 600,
            dark: 120
        },
        "the clock went back"
    );
    assert_eq!(
        Dark::next(None, 1060, 600, true),
        Dark {
            at: 1060,
            slept: 600,
            dark: 0
        },
        "the first look"
    );
}

#[test]
fn a_new_start_of_the_mac_starts_at_no_dark_wake_and_a_little_lower_is_drift() {
    let old = Some(Dark {
        at: 1000,
        slept: 6000,
        dark: 900,
    });
    assert_eq!(
        Dark::next(old, 1060, 100, true),
        Dark {
            at: 1060,
            slept: 100,
            dark: 0
        }
    );
    assert_eq!(
        Dark::next(old, 1060, 5950, true),
        Dark {
            at: 1060,
            slept: 6000,
            dark: 960
        }
    );
}

#[test]
fn the_notes_text_is_read_back_and_a_bad_line_is_none() {
    let d = Dark {
        at: 1_800_000_000,
        slept: 600,
        dark: 2880,
    };
    assert_eq!(d.text(), "1800000000 600 2880\n");
    assert_eq!(Dark::of(&d.text()), Some(d));
    assert_eq!((Dark::of("x 1 2"), Dark::of("")), (None, None));
}

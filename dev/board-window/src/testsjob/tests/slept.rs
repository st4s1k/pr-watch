use super::*;

#[test]
fn dark_wake_counts_only_for_this_start_of_the_mac() {
    assert_eq!(Slept::dark_of("1760000000 120 300\n"), Some((120.0, 300.0)));
    assert_eq!(
        (
            Slept::dark_of(""),
            Slept::dark_of("1 2"),
            Slept::dark_of("a 2 3"),
            Slept::dark_of("1 2 3 4"),
            Slept::dark_of("1 -2 3")
        ),
        (None, None, None, None, None)
    );
    assert_eq!(Slept::dark_now(Some((120.0, 300.0)), 120.0), 300.0);
    assert_eq!(Slept::dark_now(Some((120.0, 300.0)), 61.0), 300.0); // up to 1 min lower: the clock's drift
    assert_eq!(Slept::dark_now(Some((120.0, 300.0)), 10.0), 0.0); // the Mac started anew since the note
    assert_eq!(Slept::dark_now(None, 10.0), 0.0);
    assert!(Slept::clocks() >= 0.0);
}

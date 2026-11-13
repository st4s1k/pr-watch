use super::*;

#[test]
fn spans_and_paces_are_said_short() {
    assert_eq!(hours(0.99), "under 1 h");
    assert_eq!(hours(8.4), "about 8 h");
    assert_eq!(
        hours(2.5),
        "about 2 h",
        "halves go to the even one, as the page said it"
    );
    assert_eq!(per_hour(0.34), "0.3");
    assert_eq!(per_hour(4.0), "4");
    assert_eq!(per_hour(12.6), "13");
}

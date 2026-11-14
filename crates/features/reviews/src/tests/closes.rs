use super::*;

#[test]
fn a_closed_review_window_names_what_replaced_it() {
    assert_eq!(
        Close::why_closed(Kind::Review, Some("failing-check pass")),
        "replaced by the failing-check pass"
    );
    assert_eq!(
        Close::why_closed(Kind::Review, Some("conflict pass")),
        "replaced by the conflict pass"
    );
    assert_eq!(
        Close::why_closed(Kind::Review, None),
        "replaced by a newer review"
    );
    assert_eq!(
        Close::why_closed(Kind::Fix, None),
        "its job ended, the review starts"
    );
}

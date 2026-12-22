use prw_dev::cmds::usage::falls::{Fall, Falls, Span};

#[test]
fn two_falls_cut_the_week_in_three_and_add_up() {
    let fall = |at, before, after| Fall {
        at,
        before,
        after,
        estimate: false,
    };
    let falls = Falls(vec![
        fall(10, 80.0, 32.0),
        fall(20, 73.0, 0.0),
        fall(99, 50.0, 1.0),
    ]);
    let span = |from, to, base, top, keep| Span {
        from,
        to,
        base,
        top,
        keep,
    };
    assert_eq!(
        falls.spans(41.0, 0, 30),
        vec![
            span(0, 10, 0.0, 80.0, 1.0),
            span(10, 20, 32.0, 73.0, 0.4),
            span(20, 30, 0.0, 41.0, 0.0)
        ],
        "a fall after now is not there yet"
    );
    assert_eq!(
        Falls(vec![]).spans(41.0, 0, 30),
        vec![span(0, 30, 0.0, 41.0, 1.0)]
    );
    assert_eq!(falls.back(), 48.0 + 73.0 + 49.0);
    assert!(Falls::fell(37.0, 35.0) && !Falls::fell(37.0, 36.0) && !Falls::fell(36.0, 37.0));
}

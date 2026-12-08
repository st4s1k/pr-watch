use super::{AccountAnswer, REASON};
use prw_core::HostError as Error;

#[test]
fn a_long_line_is_cut_inside_its_variant() {
    let long = "x".repeat(REASON + 40);
    let cut = |error| AccountAnswer::brief_error(error).to_string().len();
    assert_eq!(cut(Error::Said(long.clone())), REASON);
    assert_eq!(cut(Error::NotModified(long.clone())), REASON);
    assert!(matches!(
        AccountAnswer::brief_error(Error::Gone(long.clone())),
        Error::Gone(_)
    ));
    assert!(matches!(
        AccountAnswer::brief_error(Error::NoNode(long)),
        Error::NoNode(_)
    ));
}

#[test]
fn a_time_out_stays_a_time_out() {
    assert!(matches!(
        AccountAnswer::brief_error(Error::TimedOut),
        Error::TimedOut
    ));
}

use super::{brief_error, REASON};
use crate::GithubError as Error;

#[test]
fn a_long_line_is_cut_inside_its_variant() {
    let long = "x".repeat(REASON + 40);
    let cut = |error| brief_error(error).to_string().len();
    assert_eq!(cut(Error::Gh(long.clone())), REASON);
    assert_eq!(cut(Error::NotModified(long.clone())), REASON);
    assert!(matches!(
        brief_error(Error::Gone(long.clone())),
        Error::Gone(_)
    ));
    assert!(matches!(brief_error(Error::NoNode(long)), Error::NoNode(_)));
}

#[test]
fn a_time_out_stays_a_time_out() {
    assert!(matches!(brief_error(Error::GhTimedOut), Error::GhTimedOut));
}

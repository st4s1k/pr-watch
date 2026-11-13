use super::{classify, Wrote};
use crate::gh::Failed;
use crate::process::STOPPED;

fn said(words: &str) -> Wrote {
    classify(Failed::Said(words.into()))
}

#[test]
fn a_killed_call_may_have_landed() {
    assert!(matches!(classify(Failed::TimedOut), Wrote::Unsure(_)));
    assert!(matches!(said(&format!("gh {STOPPED}")), Wrote::Unsure(_)));
    assert!(matches!(said("read tcp: i/o timeout"), Wrote::Unsure(_)));
}

#[test]
fn a_call_that_never_left_this_mac_is_unreached() {
    assert!(matches!(
        said("gh cannot run: no such file"),
        Wrote::Unreached(_)
    ));
    assert!(matches!(
        said("dial tcp: no such host"),
        Wrote::Unreached(_)
    ));
}

#[test]
fn githubs_no_is_a_refusal() {
    assert!(matches!(
        said("HTTP 422: Validation Failed"),
        Wrote::Refused(_)
    ));
}

#[test]
fn only_done_and_already_are_landed() {
    assert_eq!(Wrote::Done("7".into()).landed(), Ok("7".into()));
    assert_eq!(Wrote::Already.landed(), Ok(String::new()));
    assert_eq!(said("HTTP 422").landed(), Err("HTTP 422".into()));
}

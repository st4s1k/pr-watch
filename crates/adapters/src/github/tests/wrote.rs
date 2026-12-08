use super::WriteAnswer;
use prw_core::githost::Wrote;
use prw_core::process::Failed;
use prw_core::process::STOPPED;

fn said(words: &str) -> Wrote {
    WriteAnswer::classify(&Failed::Said(words.into()))
}

#[test]
fn a_killed_call_may_have_landed() {
    assert!(matches!(
        WriteAnswer::classify(&Failed::TimedOut),
        Wrote::Unsure(_)
    ));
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
    assert_eq!(Wrote::Done("7".into()).landed().unwrap(), "7");
    assert_eq!(Wrote::Already.landed().unwrap(), "");
    assert_eq!(
        said("HTTP 422").landed().unwrap_err().to_string(),
        "HTTP 422"
    );
}

#[test]
fn a_time_out_has_one_set_of_words() {
    assert_eq!(
        WriteAnswer::said(&Failed::TimedOut),
        prw_core::HostError::TimedOut.to_string()
    );
}

#[test]
fn a_failed_write_is_sorted_as_a_failed_read_is() {
    use prw_core::HostError as Error;
    let landed = |failed| WriteAnswer::classify(&failed).landed().unwrap_err();
    assert!(matches!(landed(Failed::TimedOut), Error::TimedOut));
    assert!(matches!(
        landed(Failed::Said("HTTP 404: Not Found".into())),
        Error::Gone(_)
    ));
    assert!(matches!(
        landed(Failed::Said("Could not resolve to a node".into())),
        Error::NoNode(_)
    ));
    assert!(matches!(
        landed(Failed::Said("HTTP 422".into())),
        Error::Said(_)
    ));
}

use super::WriteAnswer;
use prw_core::githost::Wrote;
use prw_core::process::{Failed, STOPPED};
use prw_core::reach::Reach;

fn said(words: &str) -> Wrote {
    WriteAnswer::classify(&Failed::Said(words.into()))
}

#[test]
fn a_killed_call_may_have_landed() {
    assert!(matches!(
        WriteAnswer::classify(&Failed::TimedOut),
        Wrote::Unsure(_)
    ));
    assert!(matches!(
        WriteAnswer::classify(&Failed::Halted(format!("gh {STOPPED}"))),
        Wrote::Unsure(_)
    ));
    assert!(matches!(
        WriteAnswer::classify(&Failed::Reach {
            reach: Reach::Lost,
            why: "read tcp: i/o timeout".into(),
        }),
        Wrote::Unsure(_)
    ));
}

#[test]
fn a_call_that_never_left_this_mac_is_unreached() {
    assert!(matches!(
        WriteAnswer::classify(&Failed::Reach {
            reach: Reach::Turned,
            why: "gh cannot run: no such file".into(),
        }),
        Wrote::Unreached(_)
    ));
    assert!(matches!(
        WriteAnswer::classify(&Failed::Reach {
            reach: Reach::Offline,
            why: "dial tcp: no such host".into(),
        }),
        Wrote::Unreached(_)
    ));
}

fn turned(why: &str) -> Wrote {
    WriteAnswer::classify(&Failed::Reach {
        reach: Reach::Turned,
        why: why.into(),
    })
}

#[test]
fn a_write_github_answers_with_a_server_error_may_have_landed() {
    for why in [
        "Internal Server Error (HTTP 500)",
        "Bad Gateway (HTTP 502)",
        "Service Unavailable (HTTP 503)",
        "Unknown (HTTP 599)",
    ] {
        assert!(
            matches!(turned(why), Wrote::Unsure(said) if said.0 == why),
            "{why}"
        );
    }
}

#[test]
fn a_write_github_turns_away_before_doing_it_is_unreached() {
    for why in [
        "Bad credentials (HTTP 401)",
        "Too Many Requests (HTTP 429)",
        "API rate limit exceeded (HTTP 403)",
        "GitHub asks for a pause until 12:05",
        "gh cannot run: no such file",
    ] {
        assert!(
            matches!(turned(why), Wrote::Unreached(said) if said.0 == why),
            "{why}"
        );
    }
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
        landed(Failed::Said("Not Found (HTTP 404)".into())),
        Error::Gone(_)
    ));
    assert!(matches!(
        landed(Failed::Reach {
            reach: Reach::Turned,
            why: "Server error at 3041a2b (HTTP 500)".into(),
        }),
        Error::Said(_)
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

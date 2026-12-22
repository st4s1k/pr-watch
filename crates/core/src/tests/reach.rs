use super::{reach, refuses_sign_in, says_network, Reach};
use crate::process::{Failed, STOPPED};

#[test]
fn a_killed_call_or_a_lost_answer_may_have_landed() {
    assert_eq!(Failed::TimedOut.reach(), Reach::Lost);
    assert_eq!(reach(&format!("gh {STOPPED}")), Reach::Lost);
    assert_eq!(reach("read tcp: i/o timeout"), Reach::Lost);
    assert_eq!(reach("read: connection reset by peer"), Reach::Lost);
    assert_eq!(
        reach("net/http: request canceled (Client.Timeout exceeded while awaiting headers)"),
        Reach::Lost
    );
    assert_eq!(reach("git took too long"), Reach::Lost);
}

#[test]
fn a_jira_answer_cut_off_part_way_is_a_network_drop() {
    let why = "the answer from https://x.atlassian.net was cut off: error decoding response body for url (https://x.atlassian.net/rest/api/3/search/jql)";
    assert_eq!(reach(why), Reach::Lost);
    assert!(says_network(why));
}

#[test]
fn a_call_that_never_left_this_mac_is_offline() {
    for words in [
        "dial tcp: no such host",
        "Could not resolve host: github.com",
        "ssh: Could not resolve hostname github.com: nodename nor servname provided",
        "fatal: unable to access: Failed to connect to github.com",
        "tls handshake failure",
        "dial tcp: connection refused",
    ] {
        assert_eq!(reach(words), Reach::Offline, "{words}");
    }
}

#[test]
fn a_host_that_turns_the_call_away_is_no_refusal() {
    for words in [
        "API rate limit exceeded",
        "GitHub asks for a pause until 2026-12-17T14:41:00Z",
        "HTTP 502: Bad Gateway",
        "HTTP 504: Gateway Timeout",
        "HTTP 401: Bad credentials",
        "fatal: Authentication failed",
        "gh cannot run: no such file",
    ] {
        assert_eq!(reach(words), Reach::Turned, "{words}");
        assert!(reach(words).unanswered());
    }
}

#[test]
fn an_answer_of_no_is_an_answer() {
    for words in [
        "HTTP 422: Validation Failed",
        "Pull request is not mergeable",
        "HTTP 404: Not Found (https://api.github.com/repos/acme/network-service/pulls)",
        "Could not resolve to a Repository with the name 'acme/ghost'. (HTTP 404)",
        " ! [remote rejected] HEAD -> x (connection to the hook lost)",
    ] {
        assert_eq!(reach(words), Reach::Answered, "{words}");
    }
}

#[test]
fn a_call_stopped_with_its_check_is_not_the_network() {
    assert!(!says_network(&format!("gh {STOPPED}")));
    assert!(says_network("dial tcp: i/o timeout"));
    assert!(!says_network("HTTP 502: Bad Gateway"));
    assert!(!says_network("HTTP 504: Gateway Timeout"));
    assert!(!says_network("API rate limit exceeded"));
}

#[test]
fn a_jira_request_with_no_answer_may_have_landed() {
    let why = "no answer from https://x.atlassian.net: error sending request for url (https://x.atlassian.net/rest/api/3/myself)";
    assert_eq!(reach(why), Reach::Lost);
    assert!(says_network(why));
}

#[test]
fn only_a_401_refuses_the_sign_in() {
    for words in [
        "Bad credentials (HTTP 401)",
        "orders still failing since 14:02 UTC: Bad credentials (HTTP 401)",
        "HTTP 401: Bad credentials",
    ] {
        assert!(refuses_sign_in(words), "{words}");
    }
    for words in [
        "Bad gateway (HTTP 502)",
        "Not Found (HTTP 404)",
        "API rate limit exceeded (HTTP 403)",
        "GitHub took over 8 s",
        "could not resolve host: github.com",
    ] {
        assert!(!refuses_sign_in(words), "{words}");
    }
}

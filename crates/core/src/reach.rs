//! How far a failed call got, read once from its words: the one list of what `gh` and `git` say when a call is lost,
//! never left this Mac, or was turned away. A caller that must tell "no answer" from "an answer: no" asks this.
use crate::process::STOPPED;

/// How far a failed call got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// It was killed or its answer was lost: it may have landed.
    Lost,
    /// The network is gone: it never left this Mac.
    Offline,
    /// The host turned it away without an answer (down, limiting calls, no login, no `gh`): nothing landed.
    Turned,
    /// The host answered, and the answer is no.
    Answered,
}

impl Reach {
    /// No answer of the host's: the next check tries again, nothing was refused.
    pub fn unanswered(self) -> bool {
        self != Reach::Answered
    }
}

/// A call that may have reached the host before its answer was lost, or that was cut off part way.
const LOST: [&str; 8] = [
    "timed out",
    "i/o timeout",
    "client.timeout",
    "connection reset",
    "took too long",
    "early eof",
    "hung up",
    "rpc failed",
];

/// What a call says when the network is gone: its phrases, never a bare word that a URL or a status line may hold.
const OFFLINE: [&str; 10] = [
    "error connecting",
    "dial tcp",
    "no such host",
    "could not resolve host",
    "could not resolve proxy",
    "unable to connect",
    "failed to connect to",
    "connection refused",
    "network is unreachable",
    "tls handshake",
];

/// What a call says when the host or the login turned it away.
const TURNED: [&str; 10] = [
    "rate limit",
    "try again",
    "http 429",
    "http 50",
    "bad gateway",
    "service unavailable",
    "could not read username",
    "authentication failed",
    "http 401",
    "cannot run",
];

/// How far a call got, by the words it ended with. A push the remote rejected got an answer, whatever else it says.
pub fn reach(why: &str) -> Reach {
    let low = why.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|word| low.contains(word));
    if low.contains("[remote rejected]") {
        Reach::Answered
    } else if low.contains(STOPPED) || says(&LOST) {
        Reach::Lost
    } else if says(&OFFLINE) {
        Reach::Offline
    } else if says(&TURNED) {
        Reach::Turned
    } else {
        Reach::Answered
    }
}

/// True when a failure's words say the network is gone: a timeout, DNS, a refused or reset connection. A pause, not an
/// error. A call stopped with its check is not the network.
pub fn says_network(why: &str) -> bool {
    !why.to_lowercase().contains(STOPPED) && matches!(reach(why), Reach::Lost | Reach::Offline)
}

#[cfg(test)]
mod tests {
    use super::{reach, says_network, Reach};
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
}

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
const LOST: [&str; 10] = [
    "timed out",
    "i/o timeout",
    "client.timeout",
    "connection reset",
    "took too long",
    "early eof",
    "hung up",
    "rpc failed",
    "was cut off",
    "error decoding response body",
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
#[path = "tests/reach.rs"]
mod tests;

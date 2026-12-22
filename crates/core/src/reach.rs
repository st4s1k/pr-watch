use crate::process::STOPPED;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Lost,
    Offline,
    Turned,
    Answered,
}

impl Reach {
    pub fn unanswered(self) -> bool {
        self != Reach::Answered
    }

    pub fn is_network(self) -> bool {
        matches!(self, Reach::Lost | Reach::Offline)
    }
}

const LOST: [&str; 11] = [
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
    "no answer from",
];

const OFFLINE: [&str; 11] = [
    "error connecting",
    "could not reach",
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

const SIGN_IN_REFUSED: &str = "http 401";

const TURNED: [&str; 11] = [
    "rate limit",
    "asks for a pause",
    "try again",
    "http 429",
    "http 50",
    "bad gateway",
    "service unavailable",
    "could not read username",
    "authentication failed",
    SIGN_IN_REFUSED,
    "cannot run",
];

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

pub fn refuses_sign_in(why: &str) -> bool {
    why.to_lowercase().contains(SIGN_IN_REFUSED)
}

pub fn says_network(why: &str) -> bool {
    !why.to_lowercase().contains(STOPPED) && matches!(reach(why), Reach::Lost | Reach::Offline)
}

#[cfg(test)]
#[path = "tests/reach.rs"]
mod tests;

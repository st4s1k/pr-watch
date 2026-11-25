// How a session's end reads (they were in runner/ts/session.ts and limitwait.ts): the usage limit, Fable's own limit, the
// network, the login, the API credit and a background task stopped, each from the last lines of its answer and its stderr,
// any case. How long to wait after the usage limit is limitwait.rs's, and when it resets reset.rs's.
use regex::Regex;
use std::sync::LazyLock;

static LIMITED: LazyLock<Regex> = LazyLock::new(|| {
    Ends::pattern(r"(?i)usage limit|hit your .*limit|reached your .*limit|limit reached|rate limit")
});
/// The limit is Fable's own ("You've reached your Fable limit"), not the plan's
static FABLE_LIMIT: LazyLock<Regex> =
    LazyLock::new(|| Ends::pattern(r"(?i)reached your fable limit"));
/// No network, VPN off, an outage
static OFFLINE: LazyLock<Regex> = LazyLock::new(|| {
    Ends::pattern(r"(?i)can't reach the api|ENOTFOUND|ECONNRESET|ETIMEDOUT|overloaded|network")
});
/// The login is gone: "Not logged in" after the VPN dropped (2026-10-06: the maintainer "retry on it too"), "Failed to
/// authenticate" for one that expired (2026-10-15 02:35), access taken away partway (2026-10-22 17:32: "disabled Claude
/// subscription access"), "Please run /login", "Invalid API key", "OAuth token". The runners wait for the login (waits.rs)
static LOGIN: LazyLock<Regex> = LazyLock::new(|| {
    Ends::pattern(
        r"(?i)not logged in|failed to authenticate|disabled claude subscription access|please run /login|invalid api key|oauth token",
    )
});
/// The API credit is gone ("Your credit balance is too low ...", billing_error; the maintainer, 2026-10-22: "yes, queue the fallback")
static CREDIT: LazyLock<Regex> =
    LazyLock::new(|| Ends::pattern(r"(?i)credit balance (is )?too low|billing_error"));
static BACKGROUND: LazyLock<Regex> =
    LazyLock::new(|| Ends::pattern(r"(?i)^Background tasks still running\b"));
static NAMES_RESET: LazyLock<Regex> =
    LazyLock::new(|| Ends::pattern(r"(?i)\bresets?\b|\|[0-9]{10}\b"));

/// How a session's end reads, from the last lines of its answer and its stderr
pub struct Ends;

impl Ends {
    fn pattern(text: &str) -> Regex {
        Regex::new(text).expect("a fixed pattern")
    }

    /// A text's lines; the empty one after its last line end is none
    pub fn split_lines(text: &str) -> Vec<&str> {
        let mut lines: Vec<&str> = text
            .split('\n')
            .map(|l| l.strip_suffix('\r').unwrap_or(l))
            .flat_map(|l| l.split('\r'))
            .collect();
        if lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop();
        }
        lines
    }

    /// The last `n` lines of each text, as tail -n
    fn last_lines<'a>(texts: &[&'a str], n: usize) -> Vec<&'a str> {
        texts
            .iter()
            .flat_map(|t| {
                Self::split_lines(t)
                    .into_iter()
                    .rev()
                    .take(n)
                    .rev()
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    fn any_line(texts: &[&str], n: usize, said: &Regex) -> bool {
        Self::last_lines(texts, n).iter().any(|l| said.is_match(l))
    }

    /// The session stopped on the account's usage limit (the week's or the 5 h window's): the last 5 lines of its answer and of
    /// its stderr
    pub fn limited(answer: &str, err: &str) -> bool {
        Self::any_line(&[answer, err], 5, &LIMITED)
    }

    pub fn fable_limited(answer: &str, err: &str) -> bool {
        Self::any_line(&[answer, err], 5, &FABLE_LIMIT)
    }

    /// That limit's line, the one that names when it resets when one does ("" when none)
    pub fn limit_line(answer: &str, err: &str) -> String {
        let said: Vec<&str> = Self::last_lines(&[answer, err], 5)
            .into_iter()
            .filter(|l| LIMITED.is_match(l))
            .collect();
        said.iter()
            .find(|l| NAMES_RESET.is_match(l))
            .or(said.first())
            .unwrap_or(&"")
            .to_string()
    }

    /// The session died on the network or the API: the last 3 lines of its answer and of its stderr
    pub fn offline(answer: &str, err: &str) -> bool {
        Self::any_line(&[answer, err], 3, &OFFLINE)
    }

    /// The session died on its login: the last 3 lines of its answer and of its stderr
    pub fn login_end(answer: &str, err: &str) -> bool {
        Self::any_line(&[answer, err], 3, &LOGIN)
    }

    /// The session ended on the API credit being gone: the last 5 lines of its answer and of its stderr
    pub fn credit_gone(answer: &str, err: &str) -> bool {
        Self::any_line(&[answer, err], 5, &CREDIT)
    }

    /// claude -p stopped what the session still ran in the background after its last turn ("Background tasks still running 10m
    /// after the last turn ...; stopping them", "... after 600s; terminating"): the last 3 lines of its stderr
    pub fn background_stopped(err: &str) -> bool {
        Self::any_line(&[err], 3, &BACKGROUND)
    }
}

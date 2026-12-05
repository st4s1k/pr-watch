use regex::Regex;
use std::sync::LazyLock;

static LIMITED: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(
        r"(?i)usage limit|hit your .*limit|reached your .*limit|limit reached|rate limit"
    )
});
static FABLE_LIMIT: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"(?i)reached your fable limit"));
static OFFLINE: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(
        r"(?i)can't reach the api|ENOTFOUND|ECONNRESET|ETIMEDOUT|ECONNREFUSED|connection refused|API Error: 5[0-9][0-9]|overloaded|network"
    )
});
static LOGIN: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(
        r"(?i)not logged in|failed to authenticate|disabled claude subscription access|please run /login|invalid api key|oauth token"
    )
});
static CREDIT: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"(?i)credit balance (is )?too low|billing_error"));
static BACKGROUND: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"(?i)^Background tasks still running\b"));
static NAMES_RESET: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"(?i)\bresets?\b|\|[0-9]{10}\b"));

pub struct Ends;

impl Ends {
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

    pub fn limited(answer: &str, err: &str) -> bool {
        Self::any_line(&[answer, err], 5, &LIMITED)
    }

    pub fn fable_limited(answer: &str, err: &str) -> bool {
        Self::any_line(&[answer, err], 5, &FABLE_LIMIT)
    }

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

    pub fn offline(answer: &str, err: &str) -> bool {
        Self::any_line(&[answer, err], 3, &OFFLINE)
    }

    pub fn login_end(answer: &str, err: &str) -> bool {
        Self::any_line(&[answer, err], 3, &LOGIN)
    }

    pub fn credit_gone(answer: &str, err: &str) -> bool {
        Self::any_line(&[answer, err], 5, &CREDIT)
    }

    pub fn background_stopped(err: &str) -> bool {
        Self::any_line(&[err], 3, &BACKGROUND)
    }
}

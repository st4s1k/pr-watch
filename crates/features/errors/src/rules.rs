use prw_types::clock;

use crate::text::Message;

pub const SEVERITIES: [&str; 4] = ["info", "warning", "error", "critical"];
pub const REOPEN_AFTER: i64 = 60 * 60;
pub const STAYS_FIXED: i64 = 10 * 60;
pub const SAME_CAUSE: i64 = 10 * 60;

pub struct Facts<'a> {
    pub severity: &'a str,
    pub notice: Option<&'a str>,
    pub notice_at: Option<i64>,
    pub recovered_at: Option<i64>,
    pub acknowledged: bool,
}

pub fn fixing(facts: &Facts, now: i64) -> bool {
    matches!(facts.notice, Some("failing" | "still"))
        && facts
            .recovered_at
            .is_some_and(|fixed| now - fixed < STAYS_FIXED)
}

pub fn next_notice(facts: &Facts, now: i64, every_minutes: i64) -> Option<&'static str> {
    if !matches!(facts.severity, "error" | "critical") {
        return None;
    }
    let told = facts
        .notice_at
        .filter(|_| matches!(facts.notice, Some("failing" | "still")));
    let Some(told) = told else {
        return Some("failing");
    };
    if facts.acknowledged || every_minutes == 0 {
        return None;
    }
    (now - told >= every_minutes * 60).then_some("still")
}

pub fn cause(message: &str) -> String {
    let said = message
        .split_once(" failed: ")
        .map_or(message, |(_, why)| why);
    Message(said).key("", None)
}

pub fn cause_in(repo: Option<&str>, message: &str) -> String {
    cause(
        repo.and_then(|repo| message.strip_prefix(repo))
            .unwrap_or(message),
    )
}

pub fn becomes_critical(before: &str, now: &str) -> bool {
    now == "critical" && before != "critical"
}

pub fn notice_text(
    notice: &str,
    severity: &str,
    source: &str,
    message: &str,
    since: i64,
) -> (String, String) {
    let name = match severity.split_at_checked(1) {
        Some((first, rest)) => format!("{}{rest}", first.to_uppercase()),
        None => severity.to_string(),
    };
    match notice {
        "recovered" => {
            let text = match message.split_once(" failed") {
                Some((what, _)) => format!("{what} works again"),
                None => format!("Fixed: {message}"),
            };
            (text, format!("Recovered · {source}"))
        }
        "still" => (
            format!("Still failing since {}: {message}", clock::stamp(since)),
            format!("{name} · {source}"),
        ),
        _ => (message.to_string(), format!("{name} · {source}")),
    }
}

#[cfg(test)]
#[path = "tests/rules.rs"]
mod tests;

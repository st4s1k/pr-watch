// How a session's end reads (they were in runner/ts/session.ts and limitwait.ts): the usage limit, Fable's own limit, the
// network, the login, the API credit and a background task stopped, each from the last lines of its answer and its stderr,
// any case; and how long a runner waits after the usage limit: until one minute after the reset its message names (the
// maintainer, 2026-10-08, when a build stopped at 20:26 on "resets 8:50pm" started again at 20:56: "30 min?"). The reset is
// a clock time and zone ("resets 8:50pm (Europe/Athens)": the next 20:50 there; no zone: the Mac's; "will reset at 3pm"
// too), or the time stamp of the older "usage limit reached|1759845600". No time in it, a zone nobody knows, or a reset more
// than 5 h away: 30 min. Pure: the time comes in.
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use regex::Regex;
use serde::Serialize;
use std::sync::LazyLock;

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("a fixed pattern")
}

static LIMITED: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)usage limit|hit your .*limit|reached your .*limit|limit reached|rate limit"));
/// The limit is Fable's own ("You've reached your Fable limit"), not the plan's
static FABLE_LIMIT: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)reached your fable limit"));
/// No network, VPN off, an outage
static OFFLINE: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)can't reach the api|ENOTFOUND|ECONNRESET|ETIMEDOUT|overloaded|network"));
/// The login is gone: "Not logged in" after the VPN dropped (2026-10-06: the maintainer "retry on it too"), "Failed to
/// authenticate" for one that expired (2026-10-15 02:35), access taken away partway (2026-10-22 17:32: "disabled Claude
/// subscription access"), "Please run /login", "Invalid API key", "OAuth token". The runners wait for the login (waits.rs)
static LOGIN: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)not logged in|failed to authenticate|disabled claude subscription access|please run /login|invalid api key|oauth token"));
/// The API credit is gone ("Your credit balance is too low ...", billing_error; the maintainer, 2026-10-22: "yes, queue the fallback")
static CREDIT: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)credit balance (is )?too low|billing_error"));
static BACKGROUND: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)^Background tasks still running\b"));
static NAMES_RESET: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)\bresets?\b|\|[0-9]{10}\b"));
static STAMP: LazyLock<Regex> = LazyLock::new(|| pattern(r"\|([0-9]{10})\b"));
static CLOCK: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)\bresets?\s+(?:at\s+)?([0-9]{1,2})(?::([0-9]{2}))?\s*(am|pm)?(?:\s*\(([^)]+)\))?"));

/// A text's lines; the empty one after its last line end is none
pub fn split_lines(text: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).flat_map(|l| l.split('\r')).collect();
    if lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines
}

/// The last `n` lines of each text, as tail -n
fn last_lines<'a>(texts: &[&'a str], n: usize) -> Vec<&'a str> {
    texts.iter().flat_map(|t| split_lines(t).into_iter().rev().take(n).rev().collect::<Vec<_>>()).collect()
}

fn any_line(texts: &[&str], n: usize, said: &Regex) -> bool {
    last_lines(texts, n).iter().any(|l| said.is_match(l))
}

/// The session stopped on the account's usage limit (the week's or the 5 h window's): the last 5 lines of its answer and of
/// its stderr
pub fn limited(answer: &str, err: &str) -> bool {
    any_line(&[answer, err], 5, &LIMITED)
}

pub fn fable_limited(answer: &str, err: &str) -> bool {
    any_line(&[answer, err], 5, &FABLE_LIMIT)
}

/// That limit's line, the one that names when it resets when one does ("" when none)
pub fn limit_line(answer: &str, err: &str) -> String {
    let said: Vec<&str> = last_lines(&[answer, err], 5).into_iter().filter(|l| LIMITED.is_match(l)).collect();
    said.iter().find(|l| NAMES_RESET.is_match(l)).or(said.first()).unwrap_or(&"").to_string()
}

/// The session died on the network or the API: the last 3 lines of its answer and of its stderr
pub fn offline(answer: &str, err: &str) -> bool {
    any_line(&[answer, err], 3, &OFFLINE)
}

/// The session died on its login: the last 3 lines of its answer and of its stderr
pub fn login_end(answer: &str, err: &str) -> bool {
    any_line(&[answer, err], 3, &LOGIN)
}

/// The session ended on the API credit being gone: the last 5 lines of its answer and of its stderr
pub fn credit_gone(answer: &str, err: &str) -> bool {
    any_line(&[answer, err], 5, &CREDIT)
}

/// claude -p stopped what the session still ran in the background after its last turn ("Background tasks still running 10m
/// after the last turn ...; stopping them", "... after 600s; terminating"): the last 3 lines of its stderr
pub fn background_stopped(err: &str) -> bool {
    any_line(&[err], 3, &BACKGROUND)
}

pub const LIMIT_WAIT: u64 = 1800; // seconds when the message names no reset time
const AFTER_RESET: i64 = 60; // seconds after the reset before the session starts again
const LONGEST: i64 = 5 * 3600; // a reset further away than this: LIMIT_WAIT instead

/// The wait in seconds, and what the runner says: "again at 20:51 (the limit resets 20:50)" or "again in 30 min"
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct LimitWait {
    pub seconds: u64,
    pub again: String,
}

/// The wait when the message names no reset time
pub fn no_reset() -> LimitWait {
    LimitWait { seconds: LIMIT_WAIT, again: format!("again in {} min", LIMIT_WAIT / 60) }
}

/// When the limit resets, and the zone its message names ("": the Mac's)
#[derive(Clone, Debug, PartialEq)]
pub struct Reset {
    pub at: Timestamp,
    pub zone: String,
}

/// The zone by its name ("": the Mac's); none for a zone nobody knows
fn zone_of(name: &str) -> Option<TimeZone> {
    if name.is_empty() { Some(TimeZone::system()) } else { TimeZone::get(name).ok() }
}

/// The next `hour`:`minute` in that zone after `now`
fn next_at(now: Timestamp, hour: i8, minute: i8, zone: &str) -> Option<Timestamp> {
    let tz = zone_of(zone)?;
    let here = now.to_zoned(tz.clone());
    let today = here.date().at(hour, minute, 0, 0);
    let target = if today <= here.datetime() { today.checked_add(1.day()).ok()? } else { today };
    Some(target.to_zoned(tz).ok()?.timestamp())
}

/// When the limit resets, from the limit's line; none when it names no time
pub fn reset_of(line: &str, now: Timestamp) -> Option<Reset> {
    if let Some(stamp) = STAMP.captures(line) {
        return Some(Reset { at: Timestamp::from_second(stamp[1].parse().ok()?).ok()?, zone: String::new() });
    }
    let m = CLOCK.captures(line)?;
    let (minutes, half) = (m.get(2), m.get(3).map(|h| h.as_str().to_lowercase()));
    if minutes.is_none() && half.is_none() {
        return None; // "resets Oct 9": a day, no time
    }
    let hour: i8 = m[1].parse().ok()?;
    let minute: i8 = minutes.map_or(Some(0), |x| x.as_str().parse().ok())?;
    let zone = m.get(4).map_or("", |z| z.as_str().trim());
    let wrong_hour = if half.is_some() { !(1..=12).contains(&hour) } else { hour > 23 };
    if minute > 59 || wrong_hour {
        return None;
    }
    let h = match half.as_deref() {
        Some(half) => hour % 12 + if half == "pm" { 12 } else { 0 },
        None => hour,
    };
    Some(Reset { at: next_at(now, h, minute, zone)?, zone: zone.to_string() })
}

/// `at` as 20:51 in that zone
fn hhmm(at: Timestamp, zone: &str) -> String {
    at.to_zoned(zone_of(zone).unwrap_or(TimeZone::UTC)).strftime("%H:%M").to_string()
}

/// The wait after the limit's line `line` ("" none) at `now`
pub fn limit_wait(line: &str, now: Timestamp) -> LimitWait {
    let Some(reset) = reset_of(line, now) else { return no_reset() };
    let left = reset.at.as_millisecond() - now.as_millisecond();
    if left <= 0 || left > LONGEST * 1000 {
        return no_reset();
    }
    let Ok(again) = Timestamp::from_millisecond(reset.at.as_millisecond() + AFTER_RESET * 1000) else { return no_reset() };
    let seconds = (again.as_millisecond() - now.as_millisecond() + 999).div_euclid(1000);
    LimitWait { seconds: seconds as u64, again: format!("again at {} (the limit resets {})", hhmm(again, &reset.zone), hhmm(reset.at, &reset.zone)) }
}

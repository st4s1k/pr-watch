//! The Claude plan's limit, met by a pass. Claude Code answers "You've hit your session limit · resets 9pm" and nothing
//! more until the plan's window resets: the pass cannot go on. The app reads that answer (the last thing in the session's
//! log, else on its screen), stops the pass without a try, puts it back in its queue at its place and holds every start
//! until the reset, 1 h when the answer names none. One plan per Mac: one hold for every queue. The Fable limit ("You've
//! reached your Fable limit") is not the plan's: the pass stops the same, but only Fable is marked limited (`fable`).
use std::path::Path;

use prw_core::fable::{self, Fable};
use prw_core::pass::PassEvent;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Who;
use prw_core::wire::Failure;
use prw_core::{clock, door, keep};
use prw_errors::Report;
use prw_pr::engine::Ctx;
use prw_sessions::record;
use prw_usage::units;
use serde_json::Value;

use crate::pass::ReviewPass;
use crate::queue::{self, Entry};
use crate::{holds, hung, pass, screen};

/// The reset the plan holds every start until (key: `all`), as seconds.
const HOLD: &str = "plan-until";
/// The reset a stopped pass waits for (key: the PR): its lock says it goes on after it.
const STOPPED: &str = "plan-stopped";
/// The Errors line of a limit; it recovers at the reset.
const SOURCE: &str = "plan-limit";

/// The end of a session's log holds its last answer.
const TAIL: u64 = 64 * 1024;
/// The last lines of its screen: the answer, the prompt box and its footer.
const LAST_LINES: usize = 15;
/// An answer that names no reset: tried again 1 h after it.
const NO_TIME: i64 = 3600;
/// A week's limit at most: a later time is misread.
const LONGEST: i64 = 8 * clock::DAY;
const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

/// The reset every start waits for, while it is ahead.
pub fn until(conn: &Connection, now: i64) -> Result<Option<i64>, Failure> {
    Ok(keep::note_get(conn, HOLD, "all")?
        .and_then(|text| text.parse::<i64>().ok())
        .filter(|until| *until > now))
}

/// The reset the stopped pass of `key` waits for, if the plan stopped it.
pub fn stopped_until(conn: &Connection, key: &str) -> Option<i64> {
    keep::note_get(conn, STOPPED, key)
        .ok()
        .flatten()
        .and_then(|text| text.parse().ok())
}

/// The pass of `key` runs again: it waits for no reset.
pub fn forget(conn: &mut Connection, key: &str) -> Result<(), Failure> {
    keep::note_del(conn, STOPPED, key)
}

fn says(text: &str) -> bool {
    let lower = text.to_lowercase();
    ((lower.contains("hit your") || lower.contains("reached your")) && lower.contains("limit"))
        || lower.contains("limit reached")
}

/// A line that is Claude Code's own answer, not Claude's words ("⏺ …") or a diff's: it starts with it.
fn starts(line: &str) -> bool {
    let lower = line.to_lowercase();
    lower.starts_with("you've hit your")
        || lower.starts_with("you've reached your")
        || lower
            .split_once("limit reached")
            .is_some_and(|(before, _)| before.split_whitespace().count() <= 2)
}

/// The limit line near the end of a session's screen, under "⎿" or alone at the start of its line.
pub fn on_screen(lines: &[String]) -> Option<String> {
    let shown: Vec<&str> = lines
        .iter()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty())
        .collect();
    let from = shown.len().saturating_sub(LAST_LINES);
    shown[from..].iter().rev().find_map(|line| {
        let said = line.trim_start_matches('⎿').trim().replace('’', "'");
        (starts(&said) && says(&said)).then_some(said)
    })
}

fn words_of(content: &Value) -> String {
    match content.as_array() {
        Some(parts) => parts
            .iter()
            .filter_map(|part| part["text"].as_str())
            .collect::<Vec<_>>()
            .join(" "),
        None => content.as_str().unwrap_or_default().to_string(),
    }
    .trim()
    .to_string()
}

/// The answer and when the log wrote it, when the plan's limit is the last thing the session said (an assistant's or a
/// user's entry; a tool's answer counts as a user's). Claude's own words that name a limit are no answer of Claude Code's:
/// those have no `isApiErrorMessage`.
pub fn in_log(path: &Path) -> Option<(String, Option<i64>)> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(size.saturating_sub(TAIL))).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    for line in text.lines().rev() {
        let Ok(entry) = serde_json::from_str::<Value>(line) else {
            continue; // the first line, cut by the seek
        };
        if !matches!(entry["type"].as_str(), Some("assistant" | "user")) {
            continue;
        }
        let said = words_of(&entry["message"]["content"]);
        let limit =
            entry["isApiErrorMessage"] == true && (entry["error"] == "rate_limit" || says(&said));
        let at = entry["timestamp"]
            .as_str()
            .and_then(|stamp| clock::parse(&format!("{}Z", stamp.get(..19)?)));
        return limit.then_some((said, at));
    }
    None
}

/// When the plan's window resets, read from the answer written at `since`: `since` + 1 h when it names no time or one
/// past a week (misread). It may be past already: an answer read late. A zone it names is this Mac's: Claude Code prints
/// the zone of the Mac it runs on.
pub fn reset_at(said: &str, since: i64) -> i64 {
    named(said, since)
        .filter(|at| *at > since && *at <= since + LONGEST)
        .unwrap_or(since + NO_TIME)
}

fn named(said: &str, since: i64) -> Option<i64> {
    if let Some((_, rest)) = said.split_once('|') {
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if digits.len() == 10 {
            return digits.parse().ok();
        }
    }
    let lower = said.to_lowercase();
    let (_, after) = lower.split_once("reset")?;
    let tokens: Vec<&str> = after
        .trim_start_matches('s')
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|token| !token.is_empty())
        .collect();
    let mut at = usize::from(tokens.first() == Some(&"at"));
    let date = tokens.get(at).and_then(|token| {
        let month = MONTHS
            .iter()
            .position(|name| token.trim_end_matches('.').starts_with(name))?;
        let day: i64 = tokens.get(at + 1)?.trim_end_matches('.').parse().ok()?;
        Some((month as i64 + 1, day))
    });
    if date.is_some() {
        at += 2;
        at += usize::from(tokens.get(at) == Some(&"at"));
    }
    let clock_time = tokens.get(at)?;
    let (digits, half) = clock_time
        .strip_suffix("am")
        .map(|digits| (digits, 0))
        .or_else(|| clock_time.strip_suffix("pm").map(|digits| (digits, 12)))?;
    let (hour, minute) = match digits.split_once(':') {
        Some((hour, minute)) => (hour.parse::<i64>().ok()?, minute.parse::<i64>().ok()?),
        None => (digits.parse::<i64>().ok()?, 0),
    };
    if !(1..=12).contains(&hour) || minute > 59 {
        return None;
    }
    let (hour, offset) = (hour % 12 + half, clock::local_offset(since));
    let here = since + offset;
    let today = here.div_euclid(clock::DAY);
    let from_midnight = hour * 3600 + minute * 60;
    let wall = match date {
        None => {
            let wall = today * clock::DAY + from_midnight;
            if wall <= here {
                wall + clock::DAY
            } else {
                wall
            }
        }
        Some((month, day)) => {
            let year = clock::civil(today).0;
            let on = |year: i64| -> Option<i64> {
                let midnight = clock::parse(&format!("{year:04}-{month:02}-{day:02}"))?;
                // "Feb 30": the date moved to another month, so it does not exist
                (clock::civil(midnight / clock::DAY) == (year, month, day))
                    .then_some(midnight + from_midnight)
            };
            let wall = on(year)?;
            // "Jan 2" read on 30 Dec is next year's
            if wall < here - clock::DAY {
                on(year + 1)?
            } else {
                wall
            }
        }
    };
    Some(wall - offset)
}

/// The plan's answer in the pass `key`'s session: (the answer, when its log wrote it).
fn met(
    ctx: &Ctx,
    state_dir: &StateDir,
    key: &str,
) -> Result<Option<(String, Option<i64>)>, Failure> {
    let Some(session) = ReviewPass::of(key)
        .session(ctx)?
        .and_then(|id| record::get(ctx.conn, &id).ok().flatten())
        .filter(|session| session.state != "ended")
    else {
        return Ok(None);
    };
    if let Some(path) = units::log_of(&session.claude) {
        return Ok(in_log(&path));
    }
    let lines = screen::lines(state_dir, &session.id);
    Ok(on_screen(&lines).map(|said| (said, None)))
}

/// Every Running pass that met the limit stops, goes back in its queue at its place and waits for the reset; a reset that
/// passed lets the starts go and marks its Errors line recovered.
pub fn run(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
    if keep::note_get(ctx.conn, HOLD, "all")?.is_some() && until(ctx.conn, ctx.now)?.is_none() {
        keep::note_del(ctx.conn, HOLD, "all")?;
        prw_errors::recovered(state_dir, SOURCE);
    }
    for key in ReviewPass::keys_in(ctx, "running")? {
        let Some((said, written)) = met(ctx, state_dir, &key)? else {
            continue;
        };
        let reset = reset_at(&said, written.unwrap_or(ctx.now));
        if fable::is_fable(&said) {
            // Fable only: its starts run on Opus, the plan's own hold stays off
            Fable::mark(ctx.conn, reset)?;
        } else {
            hold(ctx, state_dir, &said, reset)?;
        }
        stop(ctx, state_dir, &key, reset)?;
    }
    Ok(())
}

/// No pass starts until `reset`; one Errors line per reset.
fn hold(ctx: &mut Ctx, state_dir: &StateDir, said: &str, reset: i64) -> Result<(), Failure> {
    let kept = keep::note_get(ctx.conn, HOLD, "all")?;
    if reset > ctx.now && kept.as_deref() != Some(reset.to_string().as_str()) {
        keep::note_put(ctx.conn, HOLD, "all", &reset.to_string())?;
        let mut error = Report::new(SOURCE, "warning", "Claude's plan limit is reached");
        error.detail = Some(said.into());
        error.fix_hint = Some(format!(
            "Reviews go on by themselves after {}.",
            crate::lockbody::utc_time(reset)
        ));
        prw_errors::report(state_dir, &error);
    }
    Ok(())
}

/// The pass ends (no try), and waits in its queue where it was: asked for by hand it stays asked, else in the order its
/// time and size give.
fn stop(ctx: &mut Ctx, state_dir: &StateDir, key: &str, reset: i64) -> Result<(), Failure> {
    let began = door::read(ctx.conn, pass::PASS, key)?.map_or(ctx.now, |kept| kept.since);
    let review = ReviewPass::of(key);
    let by_hand = review.by_hand(ctx)?;
    let news = review.news(ctx)?;
    hung::end_running(ctx, state_dir, key, (PassEvent::Hung, Who::App))?;
    keep::note_put(ctx.conn, STOPPED, key, &reset.to_string())?;
    review.queue(ctx)?;
    if !news.is_empty() {
        review.news_put(ctx, &news)?;
    }
    let entry = Entry {
        at: began,
        lines: ctx.picture(key).map_or(0, |picture| picture.size),
        asked: if by_hand {
            Some(queue::next_ask(ctx.conn)?)
        } else {
            None
        },
        ..Entry::default()
    };
    queue::put(ctx.conn, key, &entry)?;
    holds::clear(ctx.conn, key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> i64 {
        clock::parse(text).unwrap()
    }

    fn lines(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    #[test]
    fn a_reset_of_the_hour_is_the_next_time_it_names_in_this_zone() {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "120");
        let said = "You've hit your session limit · resets 9pm (Europe/Chisinau)";
        // 10:00 UTC is 12:00 there: 9pm is that evening, 19:00 UTC
        assert_eq!(
            reset_at(said, at("2026-11-05T10:00:00Z")),
            at("2026-11-05T19:00:00Z")
        );
        // 20:00 UTC is 22:00 there: 9pm has passed, so it is tomorrow's
        assert_eq!(
            reset_at(said, at("2026-11-05T20:00:00Z")),
            at("2026-11-06T19:00:00Z")
        );
    }

    #[test]
    fn a_reset_with_a_date_and_minutes_reads_and_a_misread_one_is_an_hour_on() {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        let since = at("2026-10-08T10:00:00Z");
        assert_eq!(
            reset_at(
                "You've hit your weekly limit · resets Oct 12 at 8:30am (UTC)",
                since
            ),
            at("2026-10-12T08:30:00Z")
        );
        assert_eq!(
            reset_at("Claude AI usage limit reached|1791000000", since),
            since + NO_TIME,
            "an epoch past a week is misread"
        );
        assert_eq!(
            reset_at(
                "Claude AI usage limit reached|1791000000",
                at("2026-10-03T00:00:00Z")
            ),
            1_791_000_000
        );
        assert_eq!(
            reset_at("You've reached your Fable limit.", since),
            since + NO_TIME
        );
        assert_eq!(reset_at("resets Feb 30 at 8am", since), since + NO_TIME);
    }

    #[test]
    fn the_fable_limit_line_is_an_answer_that_names_fable() {
        let said = "You've reached your Fable limit";
        assert!(says(said) && starts(said));
        assert!(fable::is_fable(said));
        assert!(!fable::is_fable(
            "You've hit your session limit · resets 9pm (Europe/Chisinau)"
        ));
    }

    #[test]
    fn the_screen_answer_is_claude_codes_own_line_near_the_end() {
        let shown = lines(&[
            "⏺ I will tell you: you've hit your limit is what it says",
            "  ⎿  You’ve hit your session limit · resets 9pm (Europe/Chisinau)",
            "",
            "> ",
        ]);
        assert_eq!(
            on_screen(&shown).as_deref(),
            Some("You've hit your session limit · resets 9pm (Europe/Chisinau)")
        );
        assert_eq!(
            on_screen(&lines(&["⏺ you've hit your limit, says the doc"])),
            None
        );
        assert!(on_screen(&lines(&["Usage limit reached|1760000000"])).is_some());
    }
}

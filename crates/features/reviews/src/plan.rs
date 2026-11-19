//! The Claude plan's limit, met by a pass. Claude Code answers "You've hit your session limit · resets 9pm" and nothing
//! more until the plan's window resets: the pass cannot go on. The app reads that answer (the last thing in the session's
//! log, else on its screen), stops the pass without a try, puts it back in its queue at its place and holds every start
//! until the reset, 1 h when the answer names none. One plan per Mac: one hold for every queue. The Fable limit ("You've
//! reached your Fable limit") is not the plan's: the pass stops the same, but only Fable is marked limited (`fable`).
use std::path::Path;

use prw_core::clock::{self, Civil};
use prw_core::fable::{self, Fable};
use prw_core::pass::PassEvent;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Who;
use prw_core::wire::Failure;
use prw_core::{door, keep};
use prw_errors::Report;
use prw_pr::engine::Ctx;
use prw_sessions::record::Record;
use prw_usage::units;
use serde_json::Value;

use crate::holds::Hold;
use crate::hung::Hung;
use crate::lockbody::LockBody;
use crate::pass;
use crate::pass::ReviewPass;
use crate::queue::Entry;
use crate::screen::Screen;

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

/// What Claude's plan limit does to the passes.
pub struct PlanLimit;

impl PlanLimit {
    /// The reset every start waits for, while it is ahead.
    pub fn until(conn: &Connection, now: i64) -> Result<Option<i64>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(HOLD, "all")?
            .and_then(|text| text.parse::<i64>().ok())
            .filter(|until| *until > now))
    }

    /// The reset the stopped pass of `key` waits for, if the plan stopped it.
    pub fn stopped_until(conn: &Connection, key: &str) -> Option<i64> {
        keep::Keep::on(conn)
            .note_get(STOPPED, key)
            .ok()
            .flatten()
            .and_then(|text| text.parse().ok())
    }

    /// The pass of `key` runs again: it waits for no reset.
    pub fn forget(conn: &mut Connection, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(STOPPED, key)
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
            (Self::starts(&said) && Self::says(&said)).then_some(said)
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
            let said = Self::words_of(&entry["message"]["content"]);
            let limit = entry["isApiErrorMessage"] == true
                && (entry["error"] == "rate_limit" || Self::says(&said));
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
        Self::named(said, since)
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
                let year = Civil::of_days(today).year;
                let on = |year: i64| -> Option<i64> {
                    let midnight = clock::parse(&format!("{year:04}-{month:02}-{day:02}"))?;
                    // "Feb 30": the date moved to another month, so it does not exist
                    (Civil::of_days(midnight / clock::DAY) == Civil { year, month, day })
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
            .and_then(|id| Record::get(ctx.conn, &id).ok().flatten())
            .filter(|session| session.state != "ended")
        else {
            return Ok(None);
        };
        if let Some(path) = units::log_of(&session.claude) {
            return Ok(Self::in_log(&path));
        }
        let lines = Screen::lines(state_dir, &session.id);
        Ok(Self::on_screen(&lines).map(|said| (said, None)))
    }

    /// Every Running pass that met the limit stops, goes back in its queue at its place and waits for the reset; a reset that
    /// passed lets the starts go and marks its Errors line recovered.
    pub fn run(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        if keep::Keep::on(ctx.conn).note_get(HOLD, "all")?.is_some()
            && Self::until(ctx.conn, ctx.now)?.is_none()
        {
            keep::Keep::on(ctx.conn).note_del(HOLD, "all")?;
            prw_errors::Record::recovered(state_dir, SOURCE);
        }
        for key in ReviewPass::keys_in(ctx, "running")? {
            let Some((said, written)) = Self::met(ctx, state_dir, &key)? else {
                continue;
            };
            let reset = Self::reset_at(&said, written.unwrap_or(ctx.now));
            if fable::is_fable(&said) {
                // Fable only: its starts run on Opus, the plan's own hold stays off
                Fable::mark(ctx.conn, reset)?;
            } else {
                Self::hold(ctx, state_dir, &said, reset)?;
            }
            Self::stop(ctx, state_dir, &key, reset)?;
        }
        Ok(())
    }

    /// No pass starts until `reset`; one Errors line per reset.
    fn hold(ctx: &mut Ctx, state_dir: &StateDir, said: &str, reset: i64) -> Result<(), Failure> {
        let kept = keep::Keep::on(ctx.conn).note_get(HOLD, "all")?;
        if reset > ctx.now && kept.as_deref() != Some(reset.to_string().as_str()) {
            keep::Keep::on(ctx.conn).note_put(HOLD, "all", &reset.to_string())?;
            let mut error = Report::new(SOURCE, "warning", "Claude's plan limit is reached");
            error.detail = Some(said.into());
            error.fix_hint = Some(format!(
                "Reviews go on by themselves after {}.",
                LockBody::utc_time(reset)
            ));
            error.send(state_dir);
        }
        Ok(())
    }

    /// The pass ends (no try), and waits in its queue where it was: asked for by hand it stays asked, else in the order its
    /// time and size give.
    fn stop(ctx: &mut Ctx, state_dir: &StateDir, key: &str, reset: i64) -> Result<(), Failure> {
        let began = door::Kept::read(ctx.conn, pass::PASS, key)?.map_or(ctx.now, |kept| kept.since);
        let review = ReviewPass::of(key);
        let by_hand = review.by_hand(ctx)?;
        let news = review.news(ctx)?;
        Hung::end_running(ctx, state_dir, key, (PassEvent::Hung, Who::App))?;
        keep::Keep::on(ctx.conn).note_put(STOPPED, key, &reset.to_string())?;
        review.queue(ctx)?;
        if let Some(since) = &news {
            review.news_put(ctx, since)?;
        }
        let entry = Entry {
            at: began,
            lines: ctx.picture(key).map_or(0, |picture| picture.size),
            asked: if by_hand {
                Some(Entry::next_ask(ctx.conn)?)
            } else {
                None
            },
            ..Entry::default()
        };
        entry.put(ctx.conn, key)?;
        Hold::clear(ctx.conn, key)
    }
}

#[cfg(test)]
#[path = "tests/plan.rs"]
mod tests;

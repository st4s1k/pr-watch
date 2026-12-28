use prw_types::clock;

use super::log::SessionLog;
use super::logentry::LogEntry;
use super::reset::Reset;
use super::Cli;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LimitHit {
    pub text: String,
    pub at: Option<i64>,
}

pub enum LimitSource<'a> {
    Log(&'a [LogEntry]),
    Screen(&'a [String]),
}

const LAST_LINES: usize = 15;
const TAIL: u64 = 64 * 1024;
const NO_TIME: i64 = 3600;
const LONGEST: i64 = 8 * clock::DAY;
const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

impl LimitHit {
    pub fn says(text: &str) -> bool {
        let lower = text.to_lowercase();
        ((lower.contains("hit your") || lower.contains("reached your")) && lower.contains("limit"))
            || lower.contains("limit reached")
    }

    pub fn starts(line: &str) -> bool {
        let lower = line.to_lowercase();
        lower.starts_with("you've hit your")
            || lower.starts_with("you've reached your")
            || lower
                .split_once("limit reached")
                .is_some_and(|(before, _)| before.split_whitespace().count() <= 2)
    }

    pub fn screen_tail(lines: &[String]) -> Vec<String> {
        let shown: Vec<&str> = lines
            .iter()
            .map(|line| line.trim())
            .filter(|line| !line.is_empty())
            .collect();
        let from = shown.len().saturating_sub(LAST_LINES);
        shown[from..]
            .iter()
            .rev()
            .map(|line| line.trim_start_matches('⎿').trim().replace('’', "'"))
            .collect()
    }

    pub fn on_screen(lines: &[String]) -> Option<String> {
        Self::screen_tail(lines)
            .into_iter()
            .find(|said| Self::starts(said) && Self::says(said))
    }

    pub fn last_in(log: &SessionLog) -> Option<Self> {
        let entries = log.tail_entries(TAIL)?;
        log.cli().provider().limit_hit(&LimitSource::Log(&entries))
    }

    pub fn refusal_in(log: &SessionLog) -> Option<String> {
        let entries = log.tail_entries(TAIL)?;
        log.cli()
            .provider()
            .subscription_refused(&LimitSource::Log(&entries))
    }

    pub fn refusal_on_screen(cli: Cli, lines: &[String]) -> Option<String> {
        cli.provider()
            .subscription_refused(&LimitSource::Screen(lines))
    }

    pub fn reset_at(&self, seen: i64) -> Reset {
        let since = self.at.unwrap_or(seen);
        Self::named(&self.text, since)
            .filter(|at| *at > since && *at <= since + LONGEST)
            .map_or(Reset::Guessed(since + NO_TIME), Reset::Named)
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
            Some((i64::try_from(month).unwrap_or(i64::MAX) + 1, day))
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
                let (year, _, _) = clock::ymd(today);
                let on = |year: i32| -> Option<i64> {
                    let midnight = clock::parse(&format!("{year:04}-{month:02}-{day:02}"))?;
                    Some(midnight + from_midnight)
                };
                let wall = on(year)?;
                if wall < here - clock::DAY {
                    on(year + 1)?
                } else {
                    wall
                }
            }
        };
        Some(wall - offset)
    }
}

#[cfg(test)]
#[path = "../tests/limithit.rs"]
mod tests;

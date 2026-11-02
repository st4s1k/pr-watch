// The numbers in run-queue.sh usage's line (the window, the week, the pace, the gate's times and the builds' own use), read
// from the line the window keeps whole in state/.progress-usage (slow.rs). The twin of the line's regexes in
// devboard/hooks/reader/usage.ts. A line it cannot read is an error with its reason, never 0.
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

static WINDOW_WEEK: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?:(\d+) % of this 5 h window(?: \(([^)]*)\))?.*?)?(\d+) % of the week(?: \(resets ([^)]*)\))?")
});
static CALENDAR: LazyLock<Regex> =
    LazyLock::new(|| re(r"calendar (\d+(?:\.\d+)?) %, (on pace|\d+(?:\.\d+)? (?:points|%) (?:ahead|behind|to spare))"));
static TENTHS: LazyLock<Regex> = LazyLock::new(|| re(r"(\d+\.\d) % with this Mac's use since it reached"));
static BUILDS: LazyLock<Regex> = LazyLock::new(|| re(r"builds (\d+(?:\.\d+)?) % of their"));
static FROM: LazyLock<Regex> = LazyLock::new(|| re(r"from (\d+(?:\.\d+)?) % at"));
static ALLOWED: LazyLock<Regex> = LazyLock::new(|| re(r"of their (\d+(?:\.\d+)?) % today"));
static DAY: LazyLock<Regex> = LazyLock::new(|| re(r"you about (\d+(?:\.\d+)?) % a work day"));
static DAY_RATE: LazyLock<Regex> = LazyLock::new(|| re(r", (\d+(?:\.\d+)?) % a day\)"));

/// What the line says; a number or word it does not say is none ("" for a time)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Line {
    /// The 5 h window's %; none on a plan with no 5 h limit
    pub window: Option<f64>,
    pub window_resets: String,
    pub week: f64,
    pub week_resets: String,
    /// The week with its tenths, when the line says them (the shown % stays whole)
    pub week_used: Option<f64>,
    pub calendar: Option<f64>,
    /// "3 points ahead", "on pace", "49 % behind", "2 points to spare"
    pub pace: String,
    /// "Thu 14:20": when the builds' line is on pace again; "" for none
    pub back: String,
    /// "Sun 20:00": from when nothing pauses; "" for none
    pub opens: String,
    /// "no pause now": the week's last 12 h
    pub free: bool,
    pub estimated: bool,
    /// The builds' own use, % of the week ("builds 36 % of their 40 %"; a day's: since the day's start)
    pub builds: Option<f64>,
    /// A day's line: their use at the day's start ("from 2 % at 08:00")
    pub from: Option<f64>,
    /// A day's line: what they may use today ("of their 4 % today")
    pub allowed: Option<f64>,
    /// Auto (daily): your learned work day, % ("you about 7.6 % a work day")
    pub day: Option<f64>,
    /// Auto (daily): the builds' rate now, % a day (", 1.2 % a day)")
    pub day_rate: Option<f64>,
}

impl Line {
    /// The week's reset without the day's number: "Mon 02 07:00" is "Mon 07:00"
    pub fn reset(&self) -> String {
        let mut words = self.week_resets.split_whitespace();
        match (words.next(), words.next(), words.next()) {
            (Some(day), Some(number), Some(time)) if number.len() <= 2 && number.bytes().all(|b| b.is_ascii_digit()) => format!("{day} {time}"),
            _ => self.week_resets.clone(),
        }
    }
}

/// The "Tue 09:00" after `words` (the gate's times), empty when none
fn time_after(line: &str, words: &str) -> String {
    let Some(at) = line.find(&format!("{words} ")) else {
        return String::new();
    };
    let mut next = line[at + words.len() + 1..].split_whitespace();
    match (next.next(), next.next()) {
        (Some(day), Some(hm)) if hm.len() >= 5 && hm.is_char_boundary(5) && hm.as_bytes()[2] == b':' => format!("{day} {}", &hm[..5]),
        _ => String::new(),
    }
}

/// The number in the first group of `pattern`, none when the line has none
fn number(pattern: &Regex, line: &str) -> Option<f64> {
    pattern.captures(line)?[1].parse().ok()
}

/// The line of the file that says the week (and the 5 h window, on a plan that has one), and what it says; why not when
/// no line says it
pub fn line(file: &str) -> Result<Line, String> {
    let Some(text) = file.lines().find(|l| l.contains(" % of the week")) else {
        return Err("state/.progress-usage has no line that says the week".into());
    };
    let Some(m) = WINDOW_WEEK.captures(text) else {
        return Err("state/.progress-usage: the line does not say the week".into());
    };
    let parse = |text: &str| text.parse::<f64>().map_err(|_| format!("state/.progress-usage: \"{text}\" is not a number"));
    let calendar = CALENDAR.captures(text);
    Ok(Line {
        window: m.get(1).map(|g| parse(g.as_str())).transpose()?,
        window_resets: m.get(2).map_or("", |g| g.as_str()).replace("resets ", ""),
        week: parse(&m[3])?,
        week_resets: m.get(4).map_or("", |g| g.as_str()).to_string(),
        week_used: number(&TENTHS, text),
        calendar: calendar.as_ref().and_then(|c| c[1].parse().ok()),
        pace: calendar.map_or(String::new(), |c| c[2].to_string()),
        back: time_after(text, "on pace again about"),
        opens: time_after(text, "no pause from"),
        free: text.contains("no pause now"),
        estimated: text.contains('≈'),
        builds: number(&BUILDS, text),
        from: number(&FROM, text),
        allowed: number(&ALLOWED, text),
        day: number(&DAY, text),
        day_rate: number(&DAY_RATE, text),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_week_reset_drops_its_day_number_whatever_it_is() {
        let reset = |text: &str| Line { week_resets: text.into(), ..Line::default() }.reset();
        assert_eq!(reset("Mon 02 07:00"), "Mon 07:00");
        assert_eq!(reset("Mon 12 08:00"), "Mon 08:00");
        assert_eq!(reset("Tue 31 07:00"), "Tue 07:00");
        assert_eq!(reset("Mon 07:00"), "Mon 07:00");
        assert_eq!(reset(""), "");
    }

    #[test]
    fn a_plan_with_no_5_hour_limit_has_a_week_and_no_window() {
        let both = line("  14 % of this 5 h window (resets 18:00) · 62 % of the week (resets Mon 02 07:00), ok").unwrap();
        assert_eq!((both.window, both.week), (Some(14.0), 62.0));
        let week = line("  99 % of the week (resets Mon 02 07:00), 1 % a day left to spend").unwrap();
        assert_eq!((week.window, week.week, week.reset().as_str()), (None, 99.0, "Mon 07:00"));
    }
}

use crate::clock::Clock;
use crate::gate::{calendar_of, day_end_of, pace_ms, points_of, used_of};
use crate::gatebox::tenth;
use crate::pause::PauseLine;
use crate::reader::gateheld::GatePause;
use crate::reader::gaterule::Mode;
use crate::reader::usage::Usage;
use crate::theme::Tone;
use jiff::tz::TimeZone;
use num_traits::ToPrimitive;

const WAIT: &str = "They wait now.";

pub struct GateWords;

impl GateWords {
    pub fn label(mode: Mode) -> &'static str {
        match mode {
            Mode::Whole => "the whole week",
            Mode::Workdays => "all but my work days",
            Mode::Calendar => "up to the calendar",
        }
    }

    pub fn hold(p: &GatePause) -> (String, Tone) {
        let words = match (p.until.as_str(), p.next_look.as_str()) {
            ("", "") => "Waits for room".to_string(),
            ("", look) => format!("Waits for room · gate looks again {look}"),
            (until, _) => format!("Waits for room · {until}"),
        };
        (words, Tone::Plain)
    }

    fn pct(n: f64) -> String {
        format!("{}\u{a0}%", tenth(n))
    }

    fn whole(n: f64) -> String {
        format!("{n:.0}\u{a0}%")
    }

    fn days_left(u: &Usage, tz: &TimeZone) -> Option<Vec<String>> {
        let l = pace_ms(u, tz)?;
        Some(Clock::workday_names(l.now, l.to, day_end_of(u), tz))
    }

    fn kept(u: &Usage, tz: &TimeZone) -> Option<f64> {
        let days = Self::days_left(u, tz)?.len().to_f64()?;
        Some((u.gate.keep_day * days).min(100.0))
    }

    pub fn paused(u: &Usage, tz: &TimeZone) -> String {
        match (PauseLine::at(u, 0.0, tz), calendar_of(u, tz)) {
            (Some(_), Some(cal)) => {
                format!(": pause at\u{a0}{}", Self::pct(PauseLine::mark(u, cal)))
            }
            _ => String::new(),
        }
    }

    pub fn note(mode: Mode, u: &Usage, tz: &TimeZone) -> String {
        let stop = |kept: Option<f64>| {
            kept.map_or(String::new(), |k| {
                format!(": stop at\u{a0}{} now", Self::pct(100.0 - k))
            })
        };
        match mode {
            Mode::Whole => "they never wait".into(),
            Mode::Workdays => format!(
                "{} a work day{}",
                Self::pct(u.gate.keep_day),
                stop(Self::kept(u, tz))
            ),
            Mode::Calendar => format!(
                "{} ahead at most{}",
                Self::pct(points_of(u)),
                Self::paused(u, tz)
            ),
        }
    }

    pub fn now_line(mode: Mode, u: &Usage, tz: &TimeZone) -> Vec<(String, Tone)> {
        let plain = |words: String| (words, Tone::Plain);
        let wait = |over: bool| over.then(|| (WAIT.to_string(), Tone::Bad));
        let mut line = vec![];
        match mode {
            Mode::Whole => line.push(plain("Builds never wait.".into())),
            Mode::Workdays => {
                let days = Self::days_left(u, tz);
                line.push(plain(match &days {
                    None => "Work days left: not read.".into(),
                    Some(d) if d.is_empty() => "No work day left: builds may use it all.".into(),
                    Some(d) => format!(
                        "{} left: {} stays yours. Builds stop at {}.",
                        d.join(", "),
                        Self::whole(Self::kept(u, tz).unwrap_or(0.0)),
                        Self::whole(100.0 - Self::kept(u, tz).unwrap_or(0.0))
                    ),
                }));
                line.extend(wait(
                    Self::kept(u, tz)
                        .zip(used_of(u))
                        .is_some_and(|(k, used)| used > 100.0 - k),
                ));
            }
            Mode::Calendar => {
                let on = !Self::paused(u, tz).is_empty();
                let cal = calendar_of(u, tz)
                    .filter(|_| on)
                    .map(|c| Self::pct(PauseLine::mark(u, c)));
                line.push(plain(cal.map_or("On pace.".to_string(), |at| {
                    format!("Pause at\u{a0}{at}.")
                })));
            }
        }
        line
    }
}

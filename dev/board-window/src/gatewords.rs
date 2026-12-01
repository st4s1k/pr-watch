use crate::budget::allowed_of;
use crate::clock::Clock;
use crate::curve::shape_of;
use crate::gate::{builds_of, calendar_of, day_end_of, pace_ms, points_of, used_of};
use crate::gatebox::{day_name, tenth};
use crate::pause::PauseLine;
use crate::reader::gateheld::GatePause;
use crate::reader::gaterule::Mode;
use crate::reader::usage::{Usage, KEEP_DAY};
use crate::theme::Tone;
use crate::whole::Whole;
use jiff::tz::TimeZone;
use num_traits::ToPrimitive;

const WAIT: &str = "They wait now.";

pub struct GateWords;

impl GateWords {
    pub fn label(mode: Mode) -> &'static str {
        match mode {
            Mode::Auto => "auto",
            Mode::AutoDaily => "auto (daily)",
            Mode::Whole => "the whole week",
            Mode::Workdays => "all but my work days",
            Mode::Share => "all but a fixed share",
            Mode::Calendar => "up to the calendar",
            Mode::Budget => "their own budget",
            Mode::Rate => "their own rate",
            Mode::Line => "the week's line",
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

    fn free_words(u: &Usage) -> String {
        let sh = shape_of(&u.gate);
        format!(
            "{}\u{a0}{:02}:00",
            day_name(sh.free_day),
            Whole::of(sh.free_hour)
        )
    }

    fn reset_of(u: &Usage) -> String {
        u.line()
            .map_or("unknown".to_string(), |l| l.reset().replace(' ', "\u{a0}"))
    }

    fn rate_of(u: &Usage, tz: &TimeZone) -> String {
        crate::gate::week_rate(u, tz).map_or("unknown".to_string(), Self::pct)
    }

    fn days_left(u: &Usage, tz: &TimeZone) -> Option<Vec<String>> {
        let l = pace_ms(u, tz)?;
        Some(Clock::workday_names(l.now, l.to, day_end_of(u), tz))
    }

    fn kept(mode: Mode, u: &Usage, tz: &TimeZone) -> Option<f64> {
        if mode == Mode::Share {
            return Some(u.gate.keep);
        }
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
                stop(Self::kept(mode, u, tz))
            ),
            Mode::Share => format!(
                "{} kept{}",
                Self::pct(u.gate.keep),
                stop(Self::kept(mode, u, tz))
            ),
            Mode::Calendar => format!(
                "{} ahead at most{}",
                Self::pct(points_of(u)),
                Self::paused(u, tz)
            ),
            Mode::Budget => format!("{} of the week, spread evenly", Self::pct(u.gate.budget)),
            Mode::Rate if u.gate.from_now() => Self::from_now_note(u, tz),
            Mode::Rate => format!(
                "starts at {}, then {} a day",
                Self::pct(u.gate.rate_start),
                Self::pct(u.gate.rate)
            ),
            Mode::Auto => {
                let sh = shape_of(&u.gate);
                format!(
                    "{} a day at first, then {} under the calendar; no limit from {}",
                    Self::pct(sh.start),
                    Self::pct(sh.under),
                    Self::free_words(u)
                )
            }
            Mode::Line => format!(
                "{} a day to 100\u{a0}% at {}",
                Self::rate_of(u, tz),
                Self::reset_of(u)
            ),
            Mode::AutoDaily => match u.auto_day {
                Some(day) => format!(
                    "keeps your {} a work day and {} a weekend day, the rest evenly",
                    Self::pct(day),
                    Self::pct(u.auto_weekend.unwrap_or(KEEP_DAY))
                ),
                None => "learns your work day, the rest evenly".into(),
            },
        }
    }

    fn side(own: f64, allowed: f64) -> (String, Tone) {
        let n = (own.round() - allowed.round()).abs();
        let (word, tone) = if own > allowed {
            ("over", Tone::Bad)
        } else {
            ("under", Tone::Good)
        };
        let how = if n == 0.0 {
            "just".to_string()
        } else {
            Self::whole(n)
        };
        (format!("{how} {word} it."), tone)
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
                        Self::whole(Self::kept(mode, u, tz).unwrap_or(0.0)),
                        Self::whole(100.0 - Self::kept(mode, u, tz).unwrap_or(0.0))
                    ),
                }));
                line.extend(wait(
                    Self::kept(mode, u, tz)
                        .zip(used_of(u))
                        .is_some_and(|(k, used)| used > 100.0 - k),
                ));
            }
            Mode::Share => {
                let keep = u.gate.keep;
                line.push(plain(format!(
                    "Builds stop at {} of the week.",
                    Self::pct(100.0 - keep)
                )));
                line.extend(wait(used_of(u).is_some_and(|used| used > 100.0 - keep)));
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
            Mode::Budget | Mode::Rate => line.extend(Self::own_line_words(mode, u, tz)),
            Mode::Auto => {
                let allowed = allowed_of(u, tz);
                line.push(plain(match allowed {
                    Some(a) if a >= 100.0 => format!("No limit until {}.", Self::reset_of(u)),
                    Some(a) => format!(
                        "Builds' line {} now; no limit from {}.",
                        Self::pct(a),
                        Self::free_words(u)
                    ),
                    None => format!("No limit from {}.", Self::free_words(u)),
                }));
                let over =
                    u.held.is_some() || allowed.zip(builds_of(u)).is_some_and(|(a, own)| own > a);
                line.extend(wait(over));
            }
            Mode::AutoDaily => line.push(plain(Self::daily(u, tz))),
            Mode::Line => {
                line.push(plain(format!(
                    "The week's line climbs {} a day to 100\u{a0}% at {}.",
                    Self::rate_of(u, tz),
                    Self::reset_of(u)
                )));
                line.extend(wait(u.held.is_some()));
            }
        }
        line
    }

    fn own_line_words(mode: Mode, u: &Usage, tz: &TimeZone) -> Vec<(String, Tone)> {
        let plain = |words: String| (words, Tone::Plain);
        let Some(own) = builds_of(u) else {
            return vec![plain("Builds' use: not read.".into())];
        };
        let allowed = allowed_of(u, tz);
        let used = format!("Builds used {}", Self::whole(own));
        match allowed {
            None => vec![plain(format!("{used}."))],
            Some(allowed) => {
                let line = if mode == Mode::Rate {
                    "their line now is"
                } else {
                    "their share by now is"
                };
                vec![
                    plain(format!("{used}; {line} {},", Self::whole(allowed))),
                    Self::side(own, allowed),
                ]
            }
        }
    }

    pub fn from_now_note(u: &Usage, tz: &TimeZone) -> String {
        let rate = format!("{} a day from now", Self::pct(u.gate.rate));
        match crate::gate::own_line(u, tz) {
            Some(line) => format!(
                "{rate}, {} by {}",
                Self::pct(line.at(100.0).min(100.0)),
                Self::reset_of(u)
            ),
            None => rate,
        }
    }

    fn piece_room(u: &Usage, tz: &TimeZone) -> Option<f64> {
        let piece = u.pieces.last()?;
        let from = Clock::iso(&piece.at, tz)?;
        let left_days = (pace_ms(u, tz)?.to - from).to_f64()? / 86_400_000.0;
        Some((piece.per_day * left_days).max(0.0))
    }

    fn daily(u: &Usage, tz: &TimeZone) -> String {
        let Some(day) = u.auto_day else {
            return "It has not learned your work day yet.".into();
        };
        let weekend = u.auto_weekend.unwrap_or(KEEP_DAY);
        let (Some(keep), Some(used)) = (u.keep, used_of(u)) else {
            return "The work days left and the week used are not read.".into();
        };
        let room = Self::piece_room(u, tz).unwrap_or_else(|| (100.0 - used - keep).max(0.0));
        format!(
            "You use about {day:.1}\u{a0}% a work day and {weekend:.1}\u{a0}% a weekend day, and {keep:.0}\u{a0}% stays yours. Builds get {room:.0}\u{a0}% until {}, \
             evenly.",
            Self::reset_of(u)
        )
    }
}

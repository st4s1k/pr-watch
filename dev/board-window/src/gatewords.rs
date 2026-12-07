use crate::gate::{calendar_of, points_of, used_of};
use crate::gatebox::tenth;
use crate::pause::PauseLine;
use crate::reader::gateheld::GatePause;
use crate::reader::gaterule::Mode;
use crate::reader::usage::Usage;
use jiff::tz::TimeZone;
use prw_ui::theme::Tone;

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
            (until, _) => format!("Waits for room until {until}"),
        };
        (words, Tone::Muted)
    }

    fn pct(n: f64) -> String {
        format!("{}\u{a0}%", tenth(n))
    }

    fn whole(n: f64) -> String {
        format!("{n:.0}\u{a0}%")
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
        let stop = |kept: f64| format!(": stop at\u{a0}{} now", Self::pct(100.0 - kept));
        match mode {
            Mode::Whole => "they never wait".into(),
            Mode::Workdays => match u.line().and_then(|l| l.reserve) {
                Some(r) => format!("{}{}", r.words(), stop(r.kept)),
                None => format!("{} a work day", Self::pct(u.gate.keep_day)),
            },
            Mode::Calendar if u.gate.follow_line => {
                format!("follow the week's line{}", Self::paused(u, tz))
            }
            Mode::Calendar => format!(
                "{} ahead at most{}",
                Self::pct(points_of(u)),
                Self::paused(u, tz)
            ),
        }
    }

    pub fn now_line(mode: Mode, u: &Usage, tz: &TimeZone) -> Vec<(String, Tone)> {
        let plain = |words: String| (words, Tone::Muted);
        let wait = |over: bool| over.then(|| (WAIT.to_string(), Tone::Red));
        let mut line = vec![];
        match mode {
            Mode::Whole => line.push(plain("Builds never wait.".into())),
            Mode::Workdays => match u.line().and_then(|l| l.reserve) {
                None => line.push(plain("Reserve: not read.".into())),
                Some(r) => {
                    line.push(plain(format!(
                        "{}. Builds stop at {}.",
                        r.words(),
                        Self::whole(100.0 - r.kept)
                    )));
                    line.extend(wait(used_of(u).is_some_and(|used| used > 100.0 - r.kept)));
                }
            },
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

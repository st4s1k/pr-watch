// The usage figures for the devboard's Usage card and /progress (the item "The devboard's usage figures and its own eight
// commands run in Rust", parts 4 and 5): the 5-hour window when the plan has one, the week, the pace, the gate's times and the builds' own use, as numbers.
// They are what the second line of `prw-dev run usage` said in words; here they are made from the week's reading (week.rs)
// and the gate's look (look.rs), never read back from words. Printed by `prw-dev run usage --figures` as JSON of a Result,
// kept whole in state/.progress-usage by slow.rs. A number it cannot make is never 0: no calibration is an Err with its reason.
use super::extra::Extra;
use super::falls::Falls;
use super::logs::{Logs, Row};
use super::look::Pace;
use super::week::{Reading, Source};
use super::{World, DAY, HOUR, WEEK};
use crate::reader::gaterule::{Gate, Mode};
use crate::Error;
use serde::{Deserialize, Serialize};
use serde_json::json;

/// What the figures say; a number or word they do not say is none ("" for a time)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Figures {
    /// The 5 h window's %; none on a plan with no 5 h limit
    pub window: Option<f64>,
    pub window_resets: String,
    pub week: f64,
    pub week_resets: String,
    /// The week with its tenths, when it has them (the shown % stays whole)
    pub week_used: Option<f64>,
    pub calendar: Option<f64>,
    /// "2.3 % ahead", "on pace", "3.0 % to spare"
    pub pace: String,
    /// "Thu 14:20": when the builds' line is on pace again; "" for none
    pub back: String,
    /// "Sun 20:00": from when nothing pauses; "" for none
    pub opens: String,
    /// "no pause now": the week's last 12 h
    pub free: bool,
    pub estimated: bool,
    /// The builds' own use, % of the week (a day's: since the day's start)
    pub builds: Option<f64>,
    /// A day's line: their use at the day's start
    pub from: Option<f64>,
    /// What the builds may use: a day line's, today (from `from`); auto's, the curve now
    pub allowed: Option<f64>,
    /// Auto (daily): your learned work day, %
    pub day: Option<f64>,
    /// Auto (daily): the builds' rate now, % a day
    pub day_rate: Option<f64>,
    /// "Tue 10:00": the last reading, when the week comes from it; "" for none
    #[serde(default)]
    pub read_at: String,
    /// % of the week a day that is left to spend until the reset
    #[serde(default)]
    pub left_a_day: Option<f64>,
    /// Auto: the builds have no limit now (from the free moment to the reset)
    #[serde(default)]
    pub no_limit: bool,
    /// The plan's name as shown ("Ultra"); "" when the login did not say
    #[serde(default)]
    pub plan: String,
    /// The plan has no 5 h window: the last live answer listed none
    #[serde(default)]
    pub no_window: bool,
    /// The account's extra usage this month, in dollars, and its cap; none when it is off or unknown
    #[serde(default)]
    pub extra_used: Option<f64>,
    #[serde(default)]
    pub extra_limit: Option<f64>,
}

impl Figures {
    /// The week's reset without the day's number: "Mon 02 07:00" is "Mon 07:00"
    pub fn reset(&self) -> String {
        let mut words = self.week_resets.split_whitespace();
        match (words.next(), words.next(), words.next()) {
            (Some(day), Some(number), Some(time))
                if number.len() <= 2 && number.bytes().all(|b| b.is_ascii_digit()) =>
            {
                format!("{day} {time}")
            }
            _ => self.week_resets.clone(),
        }
    }

    /// A whole number as Python's f"{x:.0f}" says it
    fn whole(x: f64) -> f64 {
        format!("{x:.0}").parse().unwrap_or(x)
    }

    /// A plan's type as it is shown: its first letter upper ("ultra" is "Ultra")
    fn shown(kind: &str) -> String {
        let mut chars = kind.chars();
        chars
            .next()
            .map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
    }

    /// Keep the estimate honest for when the live numbers fail: the week's units per % (its units over its % plus the points
    /// its falls gave back), and the window's when the plan has a
    /// window of 1 % or more; the old file's window keys stay while the plan may have one, and go when it has none
    fn keep_calibration(w: &World, r: &Reading, rows: &[Row], now: i64) {
        let file = w.usage("usage-calibration.json");
        let mut cal = w
            .json(&file)
            .and_then(|c| c.as_object().cloned())
            .unwrap_or_default();
        let week_units = Row::sum(rows, |row| row.at >= r.week_reset - WEEK);
        cal.insert("at".into(), json!(World::iso(now)));
        cal.insert("week_reset".into(), json!(World::iso(r.week_reset)));
        cal.insert(
            "week_per_pct".into(),
            json!(week_units / (r.week + Falls::read(w, r.week_reset).back())),
        );
        if let (Some(window), Some(window_reset)) = (r.window.filter(|v| *v >= 1.0), r.window_reset)
        {
            cal.insert("window_reset".into(), json!(World::iso(window_reset)));
            cal.insert(
                "window_per_pct".into(),
                json!(Row::sum(rows, |row| row.at >= window_reset - 5 * HOUR) / window),
            );
        } else if r.no_window {
            cal.remove("window_reset");
            cal.remove("window_per_pct");
        }
        w.put(&file, &serde_json::Value::Object(cal));
    }

    /// The figures at `now`; why not when there is no live reading and no calibration to estimate from
    pub fn read(w: &World, now: i64) -> Result<Figures, Error> {
        let rows = Logs::new(w).since(now - WEEK); // as the plain run each minute, so the cache keeps the same files
        Figures::of(w, now, &rows).map(|(f, _, _)| f)
    }

    /// The figures from the week's replies `rows`, with the week's use (tenths) and its reset, which the plain run needs too
    pub(super) fn of(w: &World, now: i64, rows: &[Row]) -> Result<(Figures, f64, i64), Error> {
        let g = Gate::read(w.json(&w.state("gate.json")).as_ref());
        let Some(r) = Reading::read(w, now, rows) else {
            return Err(Error::Refused("no calibration: prw-dev run usage --calibrate <week %> <5h %> <week reset ISO> <5h reset ISO>, from /usage".into()));
        };
        if !r.used.is_finite() || !r.week.is_finite() {
            return Err(Error::Refused("the calibration has 0 units in 1 % of the week: prw-dev run usage --calibrate again".into()));
        }
        let pace = Pace::look(w, &g, rows, r.used, r.week_reset, now);
        if r.source == Source::Live && r.week >= 1.0 {
            Figures::keep_calibration(w, &r, rows, now);
        }
        let time = |at: Option<i64>| at.map_or(String::new(), |at| w.said(at, "%a %H:%M"));
        let extra = Extra::last(w);
        let figures = Figures {
            window: r.window.map(Figures::whole),
            window_resets: match (r.window, r.window_reset) {
                (_, Some(at)) => w.said(at, "%H:%M"),
                (Some(_), None) => "none open".to_string(),
                _ => String::new(),
            },
            week: Figures::whole(r.week),
            week_resets: w.said(r.week_reset, "%a %d %H:%M"),
            week_used: (r.source == Source::Live && r.used != r.week).then(|| Pace::r1(r.used)),
            calendar: Some(pace.calendar),
            pace: pace.pace,
            back: time(pace.back),
            opens: time(pace.opens),
            free: pace.free,
            estimated: r.source != Source::Live,
            builds: pace.builds,
            from: pace.from,
            allowed: pace.allowed,
            day: pace.day,
            day_rate: pace.day_rate,
            read_at: r.read_at.map_or(String::new(), |at| w.said(at, "%a %H:%M")),
            no_limit: pace.no_limit,
            plan: r.plan.as_deref().map_or(String::new(), Figures::shown),
            no_window: r.no_window,
            extra_used: extra.as_ref().map(|e| e.used),
            extra_limit: extra.and_then(|e| e.limit),
            left_a_day: Some(Figures::whole(
                (100.0 - r.week) / ((r.week_reset - now) as f64 / DAY as f64).max(0.01),
            )),
        };
        Ok((figures, r.used, r.week_reset))
    }

    /// The 5 h window's part of the second line, with its " · " after it; nothing on a plan with no 5 h window
    fn window_part(&self) -> String {
        if self.no_window {
            return String::new();
        }
        let resets = &self.window_resets;
        match (self.window, self.estimated) {
            (Some(_), false) if resets == "none open" => {
                "0 % of this 5 h window (none open) · ".into()
            }
            (Some(win), false) => format!("{win:.0} % of this 5 h window (resets {resets}) · "),
            (Some(win), true) => format!("≈ {win:.0} % of this 5 h window (resets {resets}) · "),
            (None, true) if !self.read_at.is_empty() => {
                "the 5 h window of the last reading has ended · ".into()
            }
            (None, true) => "no 5 h window open · ".into(),
            (None, false) => String::new(),
        }
    }

    /// The builds' own use against their line, by the gate's mode, with its comma first; nothing when they have no line
    fn builds_part(&self, g: &Gate) -> String {
        let Some(builds) = self.builds else {
            return String::new();
        };
        let (allowed, from) = (
            self.allowed.unwrap_or_default(),
            self.from.unwrap_or_default(),
        );
        match g.mode {
            Mode::Rate if g.from_now() => format!(", builds {builds:.1} % of their {allowed:.1} % ({} % a day from now)", g.rate),
            Mode::Rate => format!(", builds {builds:.1} % of their {allowed:.1} % ({} % at the start, {} % a day)", g.rate_start, g.rate),
            Mode::AutoDaily => format!(
                ", builds {builds:.1} % of their {allowed:.1} % today (from {from:.1} %, {:.1} % a day), you about {:.1} % a work day",
                self.day_rate.unwrap_or_default(),
                self.day.unwrap_or_default()
            ),
            Mode::Auto if self.no_limit => format!(", builds {builds:.1} % of their {allowed:.1} % (they have no limit until {})", self.reset()),
            Mode::Auto => format!(", builds {builds:.1} % of their {allowed:.1} % ({:.1} % under the calendar)", self.calendar.unwrap_or_default() - allowed),
            Mode::Budget => format!(", builds {builds:.1} % of their {} %", g.budget),
            _ => String::new(),
        }
    }

    /// The second line when the week is known: the 5 h window, the week and its pace, the builds, the gate's times, the tenths
    /// and where the numbers come from. Pure
    pub fn second(&self, g: &Gate) -> String {
        let plan = if self.plan.is_empty() {
            String::new()
        } else {
            format!("{} · ", self.plan)
        };
        let mut s = format!(
            "  {plan}{}{}{:.0} % of the week (resets {}), ",
            self.window_part(),
            if self.estimated { "≈ " } else { "" },
            self.week,
            self.week_resets
        );
        s += &format!(
            "{:.0} % a day left to spend; calendar {:.1} %, {}",
            self.left_a_day.unwrap_or_default(),
            self.calendar.unwrap_or_default(),
            self.pace
        );
        s += &self.builds_part(g);
        if !self.back.is_empty() {
            s += &format!(", on pace again about {}", self.back);
        }
        if self.free {
            s += ", no pause now (the week's last 12 h)";
        } else if !self.opens.is_empty() {
            s += &format!(", no pause from {}", self.opens);
        }
        if let Some(used) = self.week_used {
            s += &format!(
                ", {used} % with this Mac's use since it reached {:.0} %",
                self.week
            );
        }
        if !self.estimated {
            s += " (live, from Anthropic)";
        } else if !self.read_at.is_empty() {
            s += &format!(" (from the reading of {} on)", self.read_at);
        }
        s
    }
}

#[cfg(test)]
#[path = "tests/figures.rs"]
mod tests;

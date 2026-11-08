// The usage figures for the devboard's Usage card and /progress (the item "The devboard's usage figures and its own eight
// commands run in Rust", parts 4 and 5): the 5-hour window when the plan has one, the week, the pace, the gate's times and the builds' own use, as numbers.
// They are what the second line of `run-queue.sh usage` said in words; here they are made from the week's reading (week.rs)
// and the gate's look (look.rs), never read back from words. Printed by `prw-dev run usage --figures` as JSON of a Result,
// kept whole in state/.progress-usage by slow.rs. A number it cannot make is never 0: no calibration is an Err with its reason.
use super::look::{looked, r1, said};
use super::logs::{load_all, sum, Row};
use super::week::{iso, line_start, reading, Reading, Source};
use super::{World, DAY, HOUR, WEEK};
use crate::reader::gaterule::Gate;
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
    /// "Wed 10:00": the refill the pace line starts from; "" for none
    #[serde(default)]
    pub refill: String,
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
}

impl Figures {
    /// The week's reset without the day's number: "Mon 02 07:00" is "Mon 07:00"
    pub fn reset(&self) -> String {
        let mut words = self.week_resets.split_whitespace();
        match (words.next(), words.next(), words.next()) {
            (Some(day), Some(number), Some(time)) if number.len() <= 2 && number.bytes().all(|b| b.is_ascii_digit()) => format!("{day} {time}"),
            _ => self.week_resets.clone(),
        }
    }
}

/// A whole number as Python's f"{x:.0f}" says it
fn whole(x: f64) -> f64 {
    format!("{x:.0}").parse().unwrap_or(x)
}

/// A plan's type as it is shown: its first letter upper ("ultra" is "Ultra")
fn shown(kind: &str) -> String {
    let mut chars = kind.chars();
    chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
}

/// Keep the estimate honest for when the live numbers fail: the week's units per %, and the window's when the plan has a
/// window of 1 % or more; the old file's window keys stay while the plan may have one, and go when it has none
fn keep_calibration(w: &World, r: &Reading, rows: &[Row], now: i64) {
    let file = w.usage("usage-calibration.json");
    let mut cal = w.json(&file).and_then(|c| c.as_object().cloned()).unwrap_or_default();
    let week_units = sum(rows, |row| row.at >= line_start(w, r.week_reset, now));
    cal.insert("at".into(), json!(iso(now)));
    cal.insert("week_reset".into(), json!(iso(r.week_reset)));
    cal.insert("week_per_pct".into(), json!(week_units / r.week));
    if let (Some(window), Some(window_reset)) = (r.window.filter(|v| *v >= 1.0), r.window_reset) {
        cal.insert("window_reset".into(), json!(iso(window_reset)));
        cal.insert("window_per_pct".into(), json!(sum(rows, |row| row.at >= window_reset - 5 * HOUR) / window));
    } else if r.no_window {
        cal.remove("window_reset");
        cal.remove("window_per_pct");
    }
    w.put(&file, &serde_json::Value::Object(cal));
}

/// The figures at `now`; why not when there is no live reading and no calibration to estimate from
pub fn figures(w: &World, now: i64) -> Result<Figures, String> {
    let rows = load_all(w, now - WEEK); // as the plain run each minute, so the cache keeps the same files
    figures_of(w, now, &rows).map(|(f, _, _)| f)
}

/// The figures from the week's replies `rows`, with the week's use (tenths) and its reset, which the plain run needs too
pub(super) fn figures_of(w: &World, now: i64, rows: &[Row]) -> Result<(Figures, f64, i64), String> {
    let g = Gate::read(w.json(&w.state("gate.json")).as_ref());
    let Some(r) = reading(w, now, rows) else {
        return Err("no calibration: run-queue.sh usage --calibrate <week %> <5h %> <week reset ISO> <5h reset ISO>, from /usage".into());
    };
    if !r.used.is_finite() || !r.week.is_finite() {
        return Err("the calibration has 0 units in 1 % of the week: run-queue.sh usage --calibrate again".into());
    }
    let pace = looked(w, &g, rows, r.used, r.week_reset, now);
    if r.source == Source::Live && r.week >= 1.0 {
        keep_calibration(w, &r, rows, now);
    }
    let time = |at: Option<i64>| at.map_or(String::new(), |at| said(w, at, "%a %H:%M"));
    let refill = line_start(w, r.week_reset, now);
    let figures = Figures {
        window: r.window.map(whole),
        window_resets: match (r.window, r.window_reset) {
            (_, Some(at)) => said(w, at, "%H:%M"),
            (Some(_), None) => "none open".to_string(),
            _ => String::new(),
        },
        week: whole(r.week),
        week_resets: said(w, r.week_reset, "%a %d %H:%M"),
        week_used: (r.source == Source::Live && r.used != r.week).then(|| r1(r.used)),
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
        read_at: r.read_at.map_or(String::new(), |at| said(w, at, "%a %H:%M")),
        refill: if refill > r.week_reset - WEEK { said(w, refill, "%a %H:%M") } else { String::new() },
        no_limit: pace.no_limit,
        plan: r.plan.as_deref().map_or(String::new(), shown),
        no_window: r.no_window,
        left_a_day: Some(whole((100.0 - r.week) / ((r.week_reset - now) as f64 / DAY as f64).max(0.01))),
    };
    Ok((figures, r.used, r.week_reset))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_week_reset_drops_its_day_number_whatever_it_is() {
        let reset = |text: &str| Figures { week_resets: text.into(), ..Figures::default() }.reset();
        assert_eq!(reset("Mon 02 07:00"), "Mon 07:00");
        assert_eq!(reset("Mon 12 08:00"), "Mon 08:00");
        assert_eq!(reset("Tue 31 07:00"), "Tue 07:00");
        assert_eq!(reset("Mon 07:00"), "Mon 07:00");
        assert_eq!(reset(""), "");
    }

    #[test]
    fn the_plan_shows_with_its_multiplier() {
        assert_eq!(shown("max 20x"), "Max 20x");
    }
}

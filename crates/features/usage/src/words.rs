//! What the Usage tab says, in plain words: the head lines, PR Watch's share, a row per kind.
use prw_core::clock;

use crate::reading::Reading;
use crate::share::KindRow;

pub const TURN_ON: &str = "Turn on the read to see your plan and this in %.";
pub const SPEND: &str = "Spend less: Sonnet costs about 0.6 of Opus";
const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// The Usage tab's words.
pub struct UsageWords;

impl UsageWords {
    /// A % as the tab says it: whole from 1 up, one decimal below, "under 0.1" for a trace, "0" for none.
    pub fn percent(value: f64) -> String {
        if value >= 1.0 {
            format!("{}", (value + 0.5) as i64)
        } else if value <= 0.0 {
            "0".into()
        } else if value >= 0.05 {
            format!("{value:.1}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .into()
        } else {
            "under 0.1".into()
        }
    }

    fn passes(count: usize) -> String {
        if count == 1 {
            "1 pass".into()
        } else {
            format!("{count} passes")
        }
    }

    /// Units as a short number: "980 units", "5 K units", "2.1 M units".
    fn units(count: f64) -> String {
        if count < 1000.0 {
            format!("{} units", count.round() as i64)
        } else if count < 1_000_000.0 {
            format!("{} K units", (count / 1000.0).round() as i64)
        } else {
            format!("{:.1} M units", count / 1_000_000.0)
        }
    }

    /// One line of Activity's "Models this week": "3 passes · 1.5 M units a pass · 21 % of the use", with no word for a
    /// fact that is not known (`units` or `share` None).
    pub fn week_facts(passes: usize, units: Option<i64>, share: Option<i64>) -> String {
        let facts = [
            Some(Self::passes(passes)),
            units.map(|units| format!("{} a pass", Self::units(units as f64))),
            share.map(|share| format!("{share} % of the use")),
        ];
        facts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
    }

    /// The weekday of a day counted from 1970-01-01: "Sun" to "Sat".
    pub fn weekday(day: i64) -> &'static str {
        DAYS[usize::try_from((day + 4).rem_euclid(7)).unwrap_or(0)]
    }

    /// A time in local time: "01:20" today, "Mon 07:59" another day.
    pub fn at(secs: i64, now: i64) -> String {
        let (here, today) = (
            secs + clock::local_offset(secs),
            now + clock::local_offset(now),
        );
        let minutes = here.rem_euclid(clock::DAY) / 60;
        let time = format!("{:02}:{:02}", minutes / 60, minutes % 60);
        if here.div_euclid(clock::DAY) == today.div_euclid(clock::DAY) {
            time
        } else {
            format!("{} {time}", Self::weekday(here.div_euclid(clock::DAY)))
        }
    }

    /// "Max · Your whole week: 37 % used · resets Mon 07:59 · 5 h window 52 % · read 01:20": the plan's name when the login
    /// names one, the 5-hour window only on a plan that has it; a reading made of the last one says so.
    pub fn head(reading: &Reading, now: i64) -> String {
        let came = if reading.estimated {
            format!("estimated from the read at {}", Self::at(reading.at, now))
        } else {
            format!("read {}", Self::at(reading.at, now))
        };
        let name = reading.kind.as_deref().map(Self::plan_name);
        let window = reading
            .window
            .map(|window| format!(" · 5 h window {} %", Self::percent(window)));
        format!(
            "{}Your whole week: {} % used · resets {}{} · {came}",
            name.map_or_else(String::new, |name| format!("{name} · ")),
            Self::percent(reading.week),
            Self::at(reading.week_reset, now),
            window.unwrap_or_default()
        )
    }

    /// The plan type as the screen says it: "max" is "Max".
    fn plan_name(kind: &str) -> String {
        let mut letters = kind.chars();
        letters
            .next()
            .map(|first| first.to_uppercase().chain(letters).collect())
            .unwrap_or_default()
    }

    /// "PR Watch: about 6 % of your week on this Mac, 2 % of the window"; the parts it can tell (None: unknown yet).
    pub fn share_line(week: Option<f64>, window: Option<f64>) -> Option<String> {
        let parts: Vec<String> = [
            week.map(|week| format!("about {} % of your week on this Mac", Self::percent(week))),
            window.map(|window| format!("{} % of the window", Self::percent(window))),
        ]
        .into_iter()
        .flatten()
        .collect();
        (!parts.is_empty()).then(|| format!("PR Watch: {}", parts.join(", ")))
    }

    /// {"label", "facts": "14 passes · Opus", "share": "4 %"}; no share until a reading taught the units a %.
    pub fn kind_row(row: &KindRow, per_point: Option<f64>) -> serde_json::Value {
        let models = row.models.join(" / ");
        let facts = if models.is_empty() {
            Self::passes(row.passes)
        } else {
            format!("{} · {models}", Self::passes(row.passes))
        };
        let share = per_point.map_or(String::new(), |per_point| {
            format!("{} %", Self::percent(row.units / per_point))
        });
        serde_json::json!({"label": row.label, "facts": facts, "share": share})
    }

    /// Read off: what PR Watch used in the last 7 days, and how to see it in %.
    pub fn off_lines(rows: &[KindRow]) -> Vec<String> {
        if rows.is_empty() {
            return vec![
                "PR Watch ran no pass this week on this Mac.".into(),
                TURN_ON.into(),
            ];
        }
        vec![
            format!(
                "PR Watch this week on this Mac: {} · {}",
                Self::passes(rows.iter().map(|row| row.passes).sum()),
                Self::units(rows.iter().map(|row| row.units).sum())
            ),
            TURN_ON.into(),
        ]
    }

    /// "Can't read your plan since 14:20: HTTP 401".
    pub fn failed(since: i64, why: &str, now: i64) -> String {
        format!("Can't read your plan since {}: {why}", Self::at(since, now))
    }

    /// The notification when a limit holds PR Watch: "PR Watch waits for its week budget until about Tue 23:30".
    pub fn waits_told(held: &crate::hold::Held, now: i64) -> String {
        format!(
            "PR Watch waits for its {} until about {}",
            held.limit,
            Self::at(held.until, now)
        )
    }

    /// The tab's line while a limit holds PR Watch: "Waits: week budget · goes on about Tue 23:30".
    pub fn waits(limit: &str, until: i64, now: i64) -> String {
        format!("Waits: {limit} · goes on about {}", Self::at(until, now))
    }

    /// PR Watch's use against its limits: "PR Watch: week 6 % of its 20 % · over the budget line, now at 4 % · window 8 % of
    /// its 30 %".
    pub fn limits_head(parts: &[String]) -> String {
        if parts.is_empty() {
            String::new()
        } else {
            format!("PR Watch: {}", parts.join(" · "))
        }
    }

    /// The week's part of it: the use, the whole budget, and which side of today's budget line the use is on.
    pub fn week_part(use_: f64, budget: f64, line: f64) -> String {
        format!(
            "week {} % of its {} % · {} the budget line, now at {} %",
            Self::percent(use_),
            Self::percent(budget),
            if use_ > line { "over" } else { "under" },
            Self::percent(line)
        )
    }

    pub fn window_part(use_: f64, cap: f64) -> String {
        format!(
            "window {} % of its {} %",
            Self::percent(use_),
            Self::percent(cap)
        )
    }
}

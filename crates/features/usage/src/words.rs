use num_traits::ToPrimitive;
use prw_types::clock;
use prw_types::whole::Whole;

use crate::reading::{Reading, Wait};
use crate::share::KindRow;

pub const TURN_ON: &str = "Turn on the read to see your plan and this in %.";
pub const SPEND: &str = "Spend less: Sonnet costs about 0.6 of Opus";
const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

pub struct UsageWords;

impl UsageWords {
    pub fn percent(value: f64) -> String {
        if value >= 1.0 {
            format!("{}", Whole::of(value + 0.5))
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

    fn units(count: f64) -> String {
        if count < 1000.0 {
            format!("{} units", Whole::of(count.round()))
        } else if count < 1_000_000.0 {
            format!("{} K units", Whole::of((count / 1000.0).round()))
        } else {
            format!("{:.1} M units", count / 1_000_000.0)
        }
    }

    pub fn week_cells(passes: usize, units: Option<i64>, share: Option<i64>) -> Vec<String> {
        vec![
            Self::passes(passes),
            units.map_or_else(String::new, |units| {
                format!("{} a pass", Self::units(units.to_f64().unwrap_or_default()))
            }),
            share.map_or_else(String::new, |share| format!("{share} % of the use")),
        ]
    }

    pub fn week_facts(passes: usize, units: Option<i64>, share: Option<i64>) -> String {
        Self::week_cells(passes, units, share)
            .into_iter()
            .filter(|cell| !cell.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }

    pub fn weekday(day: i64) -> &'static str {
        DAYS[usize::try_from((day + 4).rem_euclid(7)).unwrap_or(0)]
    }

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

    pub fn waiting(wait: Wait, reading: &Reading, now: i64) -> String {
        let told = if wait.asked {
            format!(
                "Anthropic asked to wait until {}.",
                Self::at(wait.until, now)
            )
        } else {
            format!(
                "The next try comes at {}, 5 minutes after the last.",
                Self::at(wait.until, now)
            )
        };
        let old = (now - reading.at).max(0) / 60;
        let age = if old < 60 {
            format!("{old} min")
        } else {
            format!("{} h {} min", old / 60, old % 60)
        };
        format!("Waiting for the usage read. {told} Estimated from the last reading, {age} old.")
    }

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

    fn plan_name(kind: &str) -> String {
        let mut letters = kind.chars();
        letters
            .next()
            .map(|first| first.to_uppercase().chain(letters).collect())
            .unwrap_or_default()
    }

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

    pub fn kind_row_typed(row: &KindRow, per_point: Option<f64>) -> prw_answers::usage::UsageKind {
        let models = row.models.join(" / ");
        let facts = if models.is_empty() {
            Self::passes(row.passes)
        } else {
            format!("{} · {models}", Self::passes(row.passes))
        };
        let share = per_point.map_or(String::new(), |per_point| {
            format!("{} %", Self::percent(row.units / per_point))
        });
        prw_answers::usage::UsageKind {
            label: row.label.to_string(),
            facts,
            share,
        }
    }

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

    pub fn failed(since: i64, why: &str, now: i64) -> String {
        format!("Can't read your plan since {}: {why}", Self::at(since, now))
    }

    pub fn waits_told(held: &crate::held::Held, now: i64) -> String {
        format!(
            "PR Watch waits for its {} until about {}",
            held.limit,
            Self::at(held.until, now)
        )
    }

    pub fn waits(limit: &str, until: i64, now: i64) -> String {
        format!("Waits: {limit} · goes on about {}", Self::at(until, now))
    }

    pub fn limits_head(parts: &[String]) -> String {
        if parts.is_empty() {
            String::new()
        } else {
            format!("PR Watch: {}", parts.join(" · "))
        }
    }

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

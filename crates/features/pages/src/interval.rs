//! An interval as the old Settings drew it (`ui/timefield`): "a preset, or a number and a unit". config.json keeps
//! seconds. A value no preset has reads "Other", with its number in the unit that makes it whole. The presets and the
//! words are the old `TIME_PRESETS`'; each field shows only the presets of its own kind.
use prw_settings::intervals::Intervals;
use serde_json::{json, Value};

/// An interval's field: a preset, or a number and a unit.
pub struct Interval;

impl Interval {
    /// A number in a unit: whole hours in h, else minutes to a tenth. Exact when it reads back as the same seconds.
    fn shown(seconds: i64) -> (String, &'static str, bool) {
        if seconds >= 3600 && seconds % 3600 == 0 {
            return ((seconds / 3600).to_string(), "3600", true);
        }
        let tenths = (seconds as f64 / 6.0).round() as i64;
        let number = if tenths % 10 == 0 {
            (tenths / 10).to_string()
        } else {
            format!("{}.{}", tenths / 10, tenths % 10)
        };
        (number, "60", tenths * 6 == seconds)
    }

    /// Whether `kind`'s list has a preset of `seconds`.
    pub fn is_preset(kind: &str, seconds: i64) -> bool {
        Intervals::presets(kind)
            .iter()
            .any(|(at, ..)| *at == seconds)
    }

    /// The list's choices: the presets and each saved custom value no preset has, by seconds. A custom value reads as its
    /// number and unit, with no hover words.
    fn choices(kind: &str, seconds: Option<i64>, custom: &[i64]) -> Vec<(i64, Value)> {
        let mut all: Vec<(i64, Value)> = Intervals::presets(kind)
            .iter()
            .map(|(at, name, title)| {
                (
                    *at,
                    json!({"v": at.to_string(), "l": name, "t": title, "on": seconds == Some(*at)}),
                )
            })
            .collect();
        for at in custom.iter().filter(|at| !Self::is_preset(kind, **at)) {
            let (number, unit, exact) = Self::shown(*at);
            let unit = if unit == "3600" { "h" } else { "min" };
            // a value the number cannot say exactly is named in seconds, so two such values never read the same
            let name = if exact {
                format!("{number} {unit}")
            } else {
                format!("{at} s")
            };
            all.push((
                *at,
                json!({"v": at.to_string(), "l": name, "t": "", "on": seconds == Some(*at)}),
            ));
        }
        all.sort_by_key(|(at, _)| *at);
        all.dedup_by_key(|(at, _)| *at);
        all
    }

    /// The field for `value` (seconds as text): its presets and the custom values saved before, with the one in force, and
    /// the number and unit when the value is in neither. A value that is no number shows as it is, in no choice.
    pub fn view(kind: &str, value: &str, custom: &[i64]) -> Value {
        let seconds = value.trim().parse::<i64>().ok().filter(|s| *s >= 0);
        let listed = Self::choices(kind, seconds, custom);
        let known = seconds.is_some_and(|s| listed.iter().any(|(at, _)| *at == s));
        let choices: Vec<Value> = listed.into_iter().map(|(_, choice)| choice).collect();
        let (number, unit, exact) = match seconds {
            Some(s) if !known => Self::shown(s),
            _ => (String::new(), "60", true),
        };
        json!({"kind": kind, "choices": choices, "other": seconds.is_some() && !known, "number": number,
        "unit": unit, "exact": exact, "seconds": value, "bad": seconds.is_none() && !value.trim().is_empty()})
    }
}

#[cfg(test)]
#[path = "tests/interval.rs"]
mod tests;

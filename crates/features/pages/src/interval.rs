//! An interval as the old Settings drew it (`ui/timefield`): "a preset, or a number and a unit". config.json keeps
//! seconds. A value no preset has reads "Other", with its number in the unit that makes it whole. The presets and the
//! words are the old `TIME_PRESETS`'; each field shows only the presets of its own kind.
use serde_json::{json, Value};

/// (seconds, name in the list, hover words)
type Preset = (i64, &'static str, &'static str);

const CHECK: &[Preset] = &[
    (0, "Manual", "Manual: checks only when you press Check now"),
    (60, "1 min", "1 min between checks"),
    (300, "5 min", "5 min between checks"),
    (900, "15 min", "15 min between checks"),
    (1800, "30 min", "30 min between checks"),
    (3600, "1 h", "1 h between checks"),
];
const AFTER: &[Preset] = &[
    (0, "Manual", "Manual: after hours only Check now checks"),
    (60, "1 min", "1 min between checks"),
    (300, "5 min", "5 min between checks"),
    (900, "15 min", "15 min between checks"),
    (1800, "30 min", "30 min between checks"),
    (3600, "1 h", "1 h between checks"),
];
const WAIT: &[Preset] = &[
    (0, "Off", "Off: always smallest first"),
    (300, "5 min", "After 5 minutes"),
    (900, "15 min", "After 15 minutes"),
    (1800, "30 min", "After 30 minutes"),
    (3600, "1 h", "After an hour"),
];
const UPDATE: &[Preset] = &[
    (
        0,
        "Off",
        "Off: no look by itself; Check for updates still works",
    ),
    (300, "5 min", "Every 5 minutes"),
    (1800, "30 min", "Every 30 minutes"),
    (3600, "1 h", "Every hour"),
    (21600, "6 h", "Every 6 hours"),
    (86400, "1 day", "Once a day"),
];
const MERGED: &[Preset] = &[
    (0, "Off", "Off: a PR leaves the page the moment it merges"),
    (3600, "1 h", "For an hour"),
    (21600, "6 h", "For 6 hours"),
    (43200, "12 h", "For 12 hours"),
    (86400, "1 day", "For a day"),
    (259200, "3 days", "For 3 days"),
    (604800, "1 week", "For a week"),
];

fn presets(kind: &str) -> &'static [Preset] {
    match kind {
        "check" => CHECK,
        "after" => AFTER,
        "wait" => WAIT,
        "update" => UPDATE,
        _ => MERGED,
    }
}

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
    presets(kind).iter().any(|(at, ..)| *at == seconds)
}

/// The list's choices: the presets and each saved custom value no preset has, by seconds. A custom value reads as its
/// number and unit, with no hover words.
fn choices(kind: &str, seconds: Option<i64>, custom: &[i64]) -> Vec<(i64, Value)> {
    let mut all: Vec<(i64, Value)> = presets(kind)
        .iter()
        .map(|(at, name, title)| {
            (
                *at,
                json!({"v": at.to_string(), "l": name, "t": title, "on": seconds == Some(*at)}),
            )
        })
        .collect();
    for at in custom.iter().filter(|at| !is_preset(kind, **at)) {
        let (number, unit, exact) = shown(*at);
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
    let listed = choices(kind, seconds, custom);
    let known = seconds.is_some_and(|s| listed.iter().any(|(at, _)| *at == s));
    let choices: Vec<Value> = listed.into_iter().map(|(_, choice)| choice).collect();
    let (number, unit, exact) = match seconds {
        Some(s) if !known => shown(s),
        _ => (String::new(), "60", true),
    };
    json!({"kind": kind, "choices": choices, "other": seconds.is_some() && !known, "number": number,
        "unit": unit, "exact": exact, "seconds": value, "bad": seconds.is_none() && !value.trim().is_empty()})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_with_no_preset_reads_other_in_the_unit_that_makes_it_whole() {
        let one = view("check", "90", &[]);
        assert_eq!(
            (
                one["other"].clone(),
                one["number"].clone(),
                one["unit"].clone()
            ),
            (json!(true), json!("1.5"), json!("60"))
        );
        let two = view("check", "7200", &[]);
        assert_eq!(
            (
                two["other"].clone(),
                two["number"].clone(),
                two["unit"].clone()
            ),
            (json!(true), json!("2"), json!("3600"))
        );
        let preset = view("check", "300", &[]);
        assert_eq!(
            (preset["other"].clone(), preset["number"].clone()),
            (json!(false), json!(""))
        );
        assert_eq!(preset["choices"][2]["on"], json!(true));
    }

    #[test]
    fn a_value_that_is_not_whole_seconds_of_a_tenth_says_so() {
        assert!(!view("update", "100", &[])["exact"].as_bool().unwrap());
        assert!(view("update", "420", &[])["exact"].as_bool().unwrap());
    }
}

//! The rules of the fields Settings checks as you type (GET /api/config sends them) and Save applies: one set, so the
//! page and the server never disagree. A field with no value is its default, which is checked instead.
use serde_json::{json, Map, Value};

use crate::defaults::AT_ONCE_MOST;
use crate::pattern;

/// What a field's value must be.
pub enum Test {
    Required,
    /// A pattern the text matches: its JavaScript form for the page, and its twin here.
    Match(&'static str, fn(&str) -> bool),
    /// A whole number of at least `least` (and at most `most`); `off`: 0 too.
    Number {
        least: i64,
        most: Option<i64>,
        off: bool,
    },
}

pub struct Field {
    pub key: &'static str,
    pub test: Test,
    pub rule: &'static str,
    /// [value, label] of a field the page shows as a list.
    pub choices: &'static [(&'static str, &'static str)],
}

const fn number(key: &'static str, least: i64, off: bool, rule: &'static str) -> Field {
    Field {
        key,
        test: Test::Number {
            least,
            most: None,
            off,
        },
        rule,
        choices: &[],
    }
}

const fn upto(key: &'static str, (least, most): (i64, i64), rule: &'static str) -> Field {
    Field {
        key,
        test: Test::Number {
            least,
            most: Some(most),
            off: false,
        },
        rule,
        choices: &[],
    }
}

const fn pat(
    key: &'static str,
    (pattern, ok): (&'static str, fn(&str) -> bool),
    rule: &'static str,
) -> Field {
    Field {
        key,
        test: Test::Match(pattern, ok),
        rule,
        choices: &[],
    }
}

const fn pick(
    key: &'static str,
    choices: &'static [(&'static str, &'static str)],
    (pattern, ok): (&'static str, fn(&str) -> bool),
    rule: &'static str,
) -> Field {
    Field {
        key,
        test: Test::Match(pattern, ok),
        rule,
        choices,
    }
}

pub const LEVELS: &[(&str, &str)] = &[
    ("full", "Full review"),
    ("comments", "Comments only"),
    ("none", "Not reviewed"),
];
pub const METHODS: &[(&str, &str)] = &[
    ("squash", "Squash"),
    ("merge", "Merge commit"),
    ("rebase", "Rebase"),
];
pub const WHEN_BUSY: &[(&str, &str)] = &[
    ("ask", "Ask each time"),
    ("pause", "Pause the review that started by itself"),
    ("add", "Add another worker"),
    ("wait", "Wait at the front"),
];
const LIMIT: &str = "a whole number of 1 or more, or empty for no limit";
const MINUTES: &str = "a whole number of minutes, 0 or more";

pub static FIELDS: [Field; 26] = [
    pat("github_host", pattern::HOST, "a host name, e.g. github.com"),
    Field {
        key: "me",
        test: Test::Required,
        rule: "required",
        choices: &[],
    },
    pat(
        "label",
        pattern::LABEL,
        "letters, digits, dots, dashes only",
    ),
    number(
        "check_interval",
        30,
        true,
        "at least half a minute, or Manual",
    ),
    pat(
        "working_hours.from",
        pattern::HHMM,
        "a time of day, 24 h (HH:MM, e.g. 08:00)",
    ),
    pat(
        "working_hours.to",
        pattern::HHMM,
        "a time of day, 24 h (HH:MM, e.g. 08:00)",
    ),
    number(
        "after_hours_interval",
        60,
        true,
        "at least 1 min, or Manual",
    ),
    number("errors.still_failing_minutes", 0, false, MINUTES),
    pat("jira_site", pattern::HTTPS, "starts with https://"),
    number("auto_review.max_lines", 1, true, LIMIT),
    number("auto_review.max_per_day", 1, true, LIMIT),
    number(
        "auto_review.session_minutes",
        1,
        false,
        "a whole number of minutes, 1 or more",
    ),
    number("auto_review.stay_open_minutes", 0, false, MINUTES),
    number("auto_review.quiet_minutes", 0, false, MINUTES),
    number("auto_review.max_wait", 60, true, "at least 1 min, or Off"),
    upto(
        "auto_review.at_once.prs",
        (1, AT_ONCE_MOST),
        "a whole number from 1 to 8",
    ),
    upto(
        "auto_review.at_once.mine",
        (1, AT_ONCE_MOST),
        "a whole number from 1 to 8",
    ),
    pick(
        "review_level",
        LEVELS,
        pattern::ONE_OF_LEVEL,
        "Full review, Comments only or Not reviewed",
    ),
    number("update_check_interval", 300, true, "at least 5 min, or Off"),
    number("merged_keep", 60, true, "at least 1 min, or Off"),
    upto(
        "keep_logs_days",
        (1, 90),
        "a whole number of days from 1 to 90",
    ),
    pat(
        "update_branch",
        pattern::BRANCH,
        "a branch name, e.g. main or origin/main",
    ),
    upto("tickets.at_once", (1, 4), "a whole number from 1 to 4"),
    upto(
        "tickets.remind_hours",
        (1, 168),
        "a whole number from 1 to 168",
    ),
    pick(
        "auto_merge.method",
        METHODS,
        pattern::ONE_OF_METHOD,
        "Squash, Merge commit or Rebase",
    ),
    pick(
        "auto_review.when_busy",
        WHEN_BUSY,
        pattern::ONE_OF_BUSY,
        "Ask each time, Pause, Add another worker or Wait at the front",
    ),
];

pub fn field(key: &str) -> Option<&'static Field> {
    FIELDS.iter().find(|field| field.key == key)
}

/// A whole number (`5`, `5.0` or `"5"`); None for anything else (`true`, `5.5`, `"5 s"`).
pub fn whole(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64().or_else(|| {
            number
                .as_f64()
                .filter(|n| n.fract() == 0.0)
                .map(|n| n as i64)
        }),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

/// What a field says under it when `value` breaks its rule, or None.
pub fn broken(field: &Field, value: &Value) -> Option<&'static str> {
    let text = match value {
        Value::Null => String::new(),
        Value::String(text) => text.trim().to_string(),
        other => other.to_string(),
    };
    if text.is_empty() {
        return matches!(field.test, Test::Required).then_some(field.rule);
    }
    let fits = match field.test {
        Test::Required => true,
        Test::Match(_, ok) => ok(&text),
        Test::Number { least, most, off } => whole(value)
            .is_some_and(|n| (n >= least || off && n == 0) && most.is_none_or(|most| n <= most)),
    };
    (!fits).then_some(field.rule)
}

/// The rules as the page reads them: `{key: {match | least, most, off, required, rule, choices}}`.
pub fn page() -> Value {
    let mut all = Map::new();
    for field in &FIELDS {
        let mut one = json!({"rule": field.rule});
        match field.test {
            Test::Required => one["required"] = json!(true),
            Test::Match(pattern, _) => one["match"] = json!(pattern),
            Test::Number { least, most, off } => {
                one["least"] = json!(least);
                if off {
                    one["off"] = json!(true);
                }
                if let Some(most) = most {
                    one["most"] = json!(most);
                }
            }
        }
        if !field.choices.is_empty() {
            one["choices"] = json!(field.choices);
        }
        all.insert(field.key.into(), one);
    }
    Value::Object(all)
}

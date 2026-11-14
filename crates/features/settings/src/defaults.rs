//! config.json's keys and their defaults: a key left out, null or empty takes its default, and Settings shows it.
use serde_json::{json, Map, Value};

pub const AT_ONCE_MOST: i64 = 8;
pub const DEFAULT_LEVEL: &str = "comments";
/// The defaults of config.json.
pub struct Defaults;

impl Defaults {
    /// The settings that are `{"on": ...}` switches: each takes its parts' defaults one by one.
    pub const SWITCH_KEYS: [&str; 10] = [
        "notifications",
        "auto_approve",
        "suggest_conflicts",
        "investigate_checks",
        "auto_rebase",
        "auto_fix",
        "auto_push",
        "ask_again",
        "post_every_reply",
        "solve_conflicts",
    ];

    /// The keys of the top level and their defaults.
    pub fn top() -> Map<String, Value> {
        let Value::Object(map) = json!({
            "title": "PR watch", "github_host": "github.com", "me": "", "check_interval": 60,
            "working_hours": {"on": false, "from": "08:00", "to": "19:00"}, "after_hours_interval": 3600,
            "notifications": {"on": true}, "label": "local.pr-watch", "jira_site": "", "jira_team": "",
            "tickets_dir": "~/tickets", "reference_repos": [], "approval_skip_checks": [],
            "update_check_interval": 21600, "update_branch": "", "auto_update": false, "update_beta": false,
            "update_show_whats_new": true, "session_list": false, "merged_keep": 86400, "keep_logs_days": 7,
            "phone_access": false, "auto_review": {}, "errors": {}, "repos": [], "review_level": DEFAULT_LEVEL,
            "auto_approve": {"on": false}, "suggest_conflicts": {"on": true}, "investigate_checks": {"on": true},
            "groups": {}, "rules": [], "auto_rebase": {"on": false}, "auto_fix": {"on": true},
            "auto_push": {"on": true}, "solve_conflicts": {"on": true}, "ask_again": {"on": true},
            "post_every_reply": {"on": true},
        }) else {
            unreachable!("an object")
        };
        map
    }

    /// Automatic review's own keys and their defaults.
    pub fn auto_review() -> Value {
        json!({
            "on": true, "max_lines": null, "max_per_day": null, "background": true, "session_minutes": 30,
            "stay_open_minutes": 30, "quiet_minutes": 5, "max_wait": 900, "model": "", "effort": "",
            "at_once": {"prs": 1, "mine": 1}, "mine": {"on": true}, "when_busy": "ask",
        })
    }

    /// The block of each feature that has one, with its defaults.
    pub fn blocks() -> Vec<(&'static str, Value)> {
        vec![
            ("auto_merge", json!({"on": false, "method": "squash"})),
            ("errors", json!({"still_failing_minutes": 30})),
            (
                "tickets",
                json!({"auto_plan": false, "auto_build": false, "auto_full": false, "at_once": 1,
                    "testing_statuses": "", "open_up_to": "Pending", "ask_reviewers": true, "finish_in_jira": true, "remind_hours": 4,
                    "jira_moves": {"start": {"status": "In Progress", "how": "auto"},
                        "pr": {"status": "Pending", "how": "auto"}, "merge": {"status": "Closed", "how": "auto"},
                        "story": {"status": "Ready to Test", "how": "ask"},
                        "hand": {"status": "Pending", "how": "auto"}}}),
            ),
            (
                "usage",
                json!({"read": false, "week": null, "window": null, "stop_week": null, "stop_window": null,
                    "resume": false, "gap": null}),
            ),
        ]
    }

    /// Every key's default as Settings shows it.
    pub fn page() -> Value {
        let mut all = Self::top();
        for (name, block) in Self::blocks() {
            all.insert(name.into(), block);
        }
        all.insert("auto_review".into(), {
            let mut review = Self::auto_review();
            review["models"] = json!({});
            review
        });
        Value::Object(all)
    }

    /// `value` is left out: null, or text with nothing but spaces.
    pub fn empty(value: &Value) -> bool {
        value.is_null() || value.as_str().is_some_and(|text| text.trim().is_empty())
    }

    /// `source[key]`, or `defaults[key]` when it is left out.
    pub fn given(key: &str, source: &Value, defaults: &Value) -> Value {
        match &source[key] {
            value if Self::empty(value) => defaults[key].clone(),
            value => value.clone(),
        }
    }

    /// A value as Python's `bool()` reads it: what a form sends (`true`, a number, text).
    pub fn truthy(value: &Value) -> bool {
        match value {
            Value::Null => false,
            Value::Bool(on) => *on,
            Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0),
            Value::String(text) => !text.is_empty(),
            Value::Array(list) => !list.is_empty(),
            Value::Object(map) => !map.is_empty(),
        }
    }

    /// A raw config with the defaults filled in one level down: what the features read, for comparing two saves.
    pub fn expanded(raw: &Value) -> Value {
        let mut all = Self::top();
        for (name, block) in Self::blocks() {
            all.insert(name.into(), block);
        }
        all.insert("auto_review".into(), Self::auto_review());
        let mut out = Value::Object(all);
        let Some(given) = raw.as_object() else {
            return out;
        };
        for (key, value) in given.iter().filter(|(_, value)| !Self::empty(value)) {
            match (&mut out[key], value) {
                (Value::Object(base), Value::Object(own))
                    if key != "groups" && key != "working_hours" =>
                {
                    base.extend(
                        own.iter()
                            .filter(|(_, v)| !Self::empty(v))
                            .map(|(k, v)| (k.clone(), v.clone())),
                    );
                }
                (slot, value) => *slot = value.clone(),
            }
        }
        out
    }
}

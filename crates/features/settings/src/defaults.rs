use serde_json::{json, Map, Value};

pub const AT_ONCE_MOST: i64 = 8;
pub const DEFAULT_LEVEL: &str = "comments";
pub struct Defaults;

impl Defaults {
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

    pub fn top() -> Map<String, Value> {
        let Value::Object(map) = json!({
            "check_interval": 60,
            "working_hours": {"on": false, "from": "08:00", "to": "19:00"}, "after_hours_interval": 3600,
            "notifications": {"on": true}, "label": "local.pr-watch", "jira_site": "", "jira_team": "",
            "tickets_dir": "~/tickets", "reference_repos": [], "approval_skip_checks": [],
            "update_check_interval": 21600, "update_branch": "", "auto_update": false, "update_beta": false,
            "update_show_whats_new": true, "session_list": false, "merged_keep": 86400, "keep_logs_days": 7,
            "phone_access": false, "auto_review": {}, "errors": {}, "repos": [], "review_level": DEFAULT_LEVEL,
            "auto_approve": {"on": false}, "suggest_conflicts": {"on": true}, "investigate_checks": {"on": true},
            "groups": {}, "rules": [], "auto_rebase": {"on": false}, "auto_fix": {"on": false},
            "auto_push": {"on": false}, "solve_conflicts": {"on": false}, "ask_again": {"on": false},
            "post_every_reply": {"on": false},
        }) else {
            unreachable!("an object")
        };
        map
    }

    pub fn auto_review() -> Value {
        json!({
            "on": true, "max_lines": null, "max_per_day": null, "background": true, "session_minutes": 30,
            "stay_open_minutes": 30, "quiet_minutes": 5, "max_wait": 900, "model": "", "effort": "",
            "at_once": {"prs": 1, "mine": 1}, "mine": {"on": true}, "when_busy": "ask",
        })
    }

    pub fn blocks() -> Vec<(&'static str, Value)> {
        vec![
            ("auto_merge", json!({"on": false, "method": "squash"})),
            ("errors", json!({"still_failing_minutes": 30})),
            (
                "tickets",
                json!({"auto_plan": false, "auto_build": false, "auto_full": false, "at_once": 1,
                    "testing_statuses": "", "open_up_to": "Pending", "ask_reviewers": false, "finish_in_jira": true, "remind_hours": 4,
                    "jira_moves": {"start": {"status": "In Progress", "how": "auto"},
                        "pr": {"status": "Pending", "how": "auto"}, "merge": {"status": "Closed", "how": "auto"},
                        "story": {"status": "Ready to Test", "how": "ask"},
                        "hand": {"status": "Pending", "how": "auto", "subtask": "close"}}}),
            ),
            (
                "usage",
                json!({
                    "read": false, "mode": null, "follow_line": false, "points": null,
                    "keep_day": null, "pause_start": null, "corner": null, "spend": null,
                    "spend_at": null, "spend_end": null, "week": null, "window": null,
                    "stop_week": null, "stop_window": null, "resume": false, "gap": null
                }),
            ),
            (
                "sessions",
                json!({"cli": prw_core::cli::Cli::Claude.word(), "usage_fallback": true, "agy_use_credits": false, "provider_rules": []}),
            ),
            (
                "slack",
                json!({"on": false, "channels": [], "interval": 300}),
            ),
        ]
    }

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

    pub fn empty(value: &Value) -> bool {
        value.is_null() || value.as_str().is_some_and(|text| text.trim().is_empty())
    }

    pub fn given(key: &str, source: &Value, defaults: &Value) -> Value {
        match &source[key] {
            value if Self::empty(value) => defaults[key].clone(),
            value => value.clone(),
        }
    }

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

//! The rows of Settings' lists, the groups, the rules and the repos: the rule each row keeps. A problem names its own
//! row (`groups.<name>`, `rules.<i>`, `repos.<i>`), so one mistake marks one row and never the whole list. The rules
//! check (POST /api/rules/check {"config": the Settings form as Save would send it}) answers what the check finds on
//! each rule and the effective settings grid for the rules as edited, unsaved (`effective.rs`), and the first shape
//! problem (the row Save would refuse). Nothing is written.
use serde_json::{json, Map, Value};

use crate::defaults::Defaults;
use crate::effective::table;
use crate::pattern::{self, Pattern};

/// The review levels a rule may give, with the one a switch off gives.
pub const LEVEL_NAMES: [&str; 4] = ["full", "comments", "ask", "none"];
pub const RULE_SWITCHES: [&str; 3] = ["auto_approve", "suggest_conflicts", "investigate_checks"];
pub const RULE_KEYS: [&str; 4] = [
    "review_level",
    "auto_approve",
    "suggest_conflicts",
    "investigate_checks",
];

/// A problem: the field it belongs to and what it says.
pub type Problem = (String, String);

/// The rows rules.
pub struct Rows;

impl Rows {
    /// The row rules as the page reads them: `{kind: {match | keys, rule}}`.
    pub fn page() -> Value {
        let matches = |pattern: &Pattern, rule: &str| json!({"match": pattern.text, "rule": rule});
        json!({
            "group_name": matches(&pattern::GROUP, "group name \"{}\": 1 to 60 characters, no comma, not starting with @"),
            "group_login": matches(&pattern::LOGIN, "group {}: not a GitHub login: {}"),
            "group_empty": {"rule": "group {}: add at least one login"},
            "rule_both": {"rule": "rule {}: a login or a group, not both"},
            "rule_group": {"rule": "rule {}: no group named {}"},
            "rule_login": matches(&pattern::LOGIN, "rule {}: not a GitHub login: {}"),
            "rule_level": {"rule": "rule {}: Full review, Comments only, Only when you ask or Not reviewed"},
            "rule_sets": {"keys": RULE_KEYS, "rule": "rule {}: set what it changes (review level, approval or conflicts)"},
            "rule_where": {"keys": ["repo", "author", "group"],
                "rule": "rule {}: pick a repo, a login or a group (for everyone, use the settings above)"},
            "repo": matches(&pattern::REPO, "owner/name"),
            "repo_name": matches(&pattern::NAME, "short name must be unique, letters/digits/dashes"),
            "repo_host": matches(&pattern::HOST, "host must be a host name"),
        })
    }

    /// Whether a repo row's error is about one of its details (short name, host or local folder), which the page opens.
    /// The texts are written above (`repo_name`, `repo_host`) and in `check.rs` (`local folder: ...`).
    pub fn is_detail_error(error: &str) -> bool {
        ["short name", "host", "local folder"]
            .iter()
            .any(|start| error.starts_with(start))
    }

    fn say(kind: &str, values: &[&str]) -> String {
        let mut text = Self::page()[kind]["rule"]
            .as_str()
            .unwrap_or("")
            .to_string();
        for value in values {
            text = text.replacen("{}", value, 1);
        }
        text
    }

    fn text_of(value: &Value) -> String {
        value.as_str().unwrap_or("").trim().to_string()
    }

    /// How specific a rule is: on a repo 1, a group 2, a login 3, a repo and a group 4, a repo and a login 5; 0 for none.
    pub fn rank(rule: &Value) -> i64 {
        let has = |key: &str| !Self::text_of(&rule[key]).is_empty();
        let author = if has("group") {
            2
        } else if has("author") {
            3
        } else {
            0
        };
        author
            + if has("repo") && author > 0 {
                2
            } else {
                i64::from(has("repo"))
            }
    }

    fn problem(field: String, text: String) -> Option<Problem> {
        Some((field, text))
    }

    /// (groups, rules, first problem) of a raw config: the groups `{name: [logins]}` and the rules as Save writes them
    /// (empty parts left out). A rule names at most one of a login and a group, a group that exists, and sets something.
    pub fn review_rules(raw: &Value) -> (Value, Value, Option<Problem>) {
        let (mut groups, mut rules) = (Map::new(), Vec::new());
        let empty = |value: &Value| Defaults::empty(value);
        if !empty(&raw["groups"]) && !raw["groups"].is_object() {
            return (
                json!({}),
                json!([]),
                Self::problem("groups".into(), "groups: a name and its logins each".into()),
            );
        }
        if !empty(&raw["rules"]) && !raw["rules"].is_array() {
            return (
                json!({}),
                json!([]),
                Self::problem("rules".into(), "rules: a list".into()),
            );
        }
        let given = raw["groups"].as_object().cloned().unwrap_or_default();
        for (name, logins) in &given {
            let (field, name) = (format!("groups.{name}"), name.trim().to_string());
            let logins: Vec<String> = logins
                .as_array()
                .into_iter()
                .flatten()
                .map(Self::text_of)
                .filter(|l| !l.is_empty())
                .collect();
            if !pattern::GROUP.fits(&name) {
                return (
                    Value::Object(groups),
                    json!(rules),
                    Self::problem(field, Self::say("group_name", &[&name])),
                );
            }
            let bad = logins.iter().find(|login| !pattern::LOGIN.fits(login));
            if bad.is_some() || logins.is_empty() {
                let text = bad.map_or_else(
                    || Self::say("group_empty", &[&name]),
                    |bad| Self::say("group_login", &[&name, bad]),
                );
                return (
                    Value::Object(groups),
                    json!(rules),
                    Self::problem(field, text),
                );
            }
            let mut seen = Vec::new();
            for login in logins {
                if !seen.contains(&login) {
                    seen.push(login);
                }
            }
            groups.insert(name, json!(seen));
        }
        let given = raw["rules"].as_array().cloned().unwrap_or_default();
        let mut order: Vec<usize> = (0..given.len()).collect();
        order.sort_by_key(|at| (-Self::rank(&given[*at]), -(*at as i64)));
        for (index, rule) in given.iter().enumerate() {
            let number = (order.iter().position(|at| *at == index).unwrap_or(0) + 1).to_string();
            let field = format!("rules.{index}");
            let mut cleaned = Map::new();
            for key in ["repo", "author", "group"] {
                if !Self::text_of(&rule[key]).is_empty() {
                    cleaned.insert(key.into(), json!(Self::text_of(&rule[key])));
                }
            }
            let stop = |text: String| {
                (
                    Value::Object(groups.clone()),
                    json!(rules.clone()),
                    Self::problem(field.clone(), text),
                )
            };
            if cleaned.contains_key("author") && cleaned.contains_key("group") {
                return stop(Self::say("rule_both", &[&number]));
            }
            if let Some(group) = cleaned.get("group").and_then(Value::as_str) {
                if !groups.contains_key(group) {
                    return stop(Self::say("rule_group", &[&number, group]));
                }
            }
            if let Some(author) = cleaned.get("author").and_then(Value::as_str) {
                if !pattern::LOGIN.fits(author) {
                    return stop(Self::say("rule_login", &[&number, author]));
                }
            }
            if !empty(&rule["review_level"]) {
                match rule["review_level"]
                    .as_str()
                    .filter(|level| LEVEL_NAMES.contains(level))
                {
                    Some(level) => cleaned.insert("review_level".into(), json!(level)),
                    None => return stop(Self::say("rule_level", &[&number])),
                };
            }
            for key in RULE_SWITCHES {
                if let Some(on) = rule[key].as_bool() {
                    cleaned.insert(key.into(), json!(on));
                }
            }
            if !RULE_KEYS.iter().any(|key| cleaned.contains_key(*key)) {
                return stop(Self::say("rule_sets", &[&number]));
            }
            if !["repo", "author", "group"]
                .iter()
                .any(|key| cleaned.contains_key(*key))
            {
                return stop(Self::say("rule_where", &[&number]));
            }
            rules.push(Value::Object(cleaned));
        }
        (Value::Object(groups), json!(rules), None)
    }

    /// The rule a repo row breaks, or None: owner/name, a short name not in `names`, a host name when it has its own.
    pub fn repo_problem(repo: &str, name: &str, host: &str, names: &[String]) -> Option<String> {
        if !pattern::REPO.fits(repo) {
            return Some(Self::say("repo", &[]));
        }
        if !pattern::NAME.fits(name) || names.iter().any(|taken| taken == name) {
            return Some(Self::say("repo_name", &[]));
        }
        (!host.is_empty() && !pattern::HOST.fits(host)).then(|| Self::say("repo_host", &[]))
    }

    pub fn check(request: &Value) -> (u16, Value) {
        let Some(form) = request["config"].as_object() else {
            return (
                400,
                json!({"ok": false, "message": "send {\"config\": <the Settings form's config>}"}),
            );
        };
        let form = Value::Object(form.clone());
        let (_, _, problem) = Self::review_rules(&form);
        let mut answer = table(&Defaults::expanded(&form));
        answer["ok"] = json!(true);
        answer["problem"] =
            json!(problem.map(|(field, text)| json!({"field": field, "text": text})));
        answer["builtins"] = json!({"repos": {}, "everyone": {"note": ""}});
        (200, answer)
    }
}

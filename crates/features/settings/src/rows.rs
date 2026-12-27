use prw_core::rulescope::RuleScope;
use serde_json::{json, Map, Value};
use std::cmp::Reverse;

use crate::defaults::Defaults;
use crate::pattern::{self, Pattern};

pub const LEVEL_NAMES: [&str; 4] = ["full", "comments", "ask", "none"];
pub const RULE_SWITCHES: [&str; 3] = ["auto_approve", "suggest_conflicts", "investigate_checks"];
pub const RULE_KEYS: [&str; 4] = [
    "review_level",
    "auto_approve",
    "suggest_conflicts",
    "investigate_checks",
];
const SCOPE_KEYS: [&str; 3] = ["repo", "author", "group"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub field: String,
    pub text: String,
}

pub struct Rows;

impl Rows {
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

    pub fn rank(rule: &Value) -> i64 {
        let Some(scope) = RuleScope::of(rule) else {
            return 0;
        };
        let author = if !scope.group.is_empty() {
            2
        } else if !scope.author.is_empty() {
            3
        } else {
            0
        };
        let on_repo = i64::from(!scope.repo.is_empty());
        author + on_repo * if author > 0 { 2 } else { 1 }
    }

    pub fn review_rules(raw: &Value) -> (Value, Value, Option<Problem>) {
        if let Some(problem) = Self::shape_problem(raw) {
            return (json!({}), json!([]), Some(problem));
        }
        let (groups, problem) = Self::clean_groups(raw["groups"].as_object());
        if let Some(problem) = problem {
            return (Value::Object(groups), json!([]), Some(problem));
        }
        let given = raw["rules"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let (rules, problem) = Self::clean_rules(given, &groups);
        (Value::Object(groups), json!(rules), problem)
    }

    fn shape_problem(raw: &Value) -> Option<Problem> {
        if !Defaults::empty(&raw["groups"]) && !raw["groups"].is_object() {
            return Some(Problem {
                field: "groups".into(),
                text: "groups: a name and its logins each".into(),
            });
        }
        if !Defaults::empty(&raw["rules"]) && !raw["rules"].is_array() {
            return Some(Problem {
                field: "rules".into(),
                text: "rules: a list".into(),
            });
        }
        None
    }

    fn clean_groups(given: Option<&Map<String, Value>>) -> (Map<String, Value>, Option<Problem>) {
        let mut groups = Map::new();
        for (name, logins) in given.into_iter().flatten() {
            match Self::clean_group(name, logins) {
                Ok((clean_name, seen)) => {
                    groups.insert(clean_name, json!(seen));
                }
                Err(problem) => return (groups, Some(problem)),
            }
        }
        (groups, None)
    }

    fn clean_group(raw_name: &str, raw_logins: &Value) -> Result<(String, Vec<String>), Problem> {
        let field = format!("groups.{raw_name}");
        let name = raw_name.trim().to_string();
        if !pattern::GROUP.fits(&name) {
            return Err(Problem {
                field,
                text: Self::say("group_name", &[&name]),
            });
        }
        let logins: Vec<String> = raw_logins
            .as_array()
            .into_iter()
            .flatten()
            .map(Self::text_of)
            .filter(|l| !l.is_empty())
            .collect();
        let bad = logins.iter().find(|login| !pattern::LOGIN.fits(login));
        if bad.is_some() || logins.is_empty() {
            let text = bad.map_or_else(
                || Self::say("group_empty", &[&name]),
                |bad| Self::say("group_login", &[&name, bad]),
            );
            return Err(Problem { field, text });
        }
        let mut seen = Vec::new();
        for login in logins {
            if !seen.contains(&login) {
                seen.push(login);
            }
        }
        Ok((name, seen))
    }

    fn clean_rules(given: &[Value], groups: &Map<String, Value>) -> (Vec<Value>, Option<Problem>) {
        let mut order: Vec<usize> = (0..given.len()).collect();
        order.sort_by_key(|at| (-Self::rank(&given[*at]), Reverse(*at)));
        let mut rules = Vec::new();
        for (index, rule) in given.iter().enumerate() {
            let number = (order.iter().position(|at| *at == index).unwrap_or(0) + 1).to_string();
            match Self::clean_rule(rule, index, &number, groups) {
                Ok(cleaned) => rules.push(cleaned),
                Err(problem) => return (rules, Some(problem)),
            }
        }
        (rules, None)
    }

    fn clean_rule(
        rule: &Value,
        index: usize,
        number: &str,
        groups: &Map<String, Value>,
    ) -> Result<Value, Problem> {
        let field = format!("rules.{index}");
        let mut cleaned = Self::rule_scope(rule, &field, number, groups)?;
        Self::rule_changes(rule, &field, number, &mut cleaned)?;
        if !SCOPE_KEYS.iter().any(|key| cleaned.contains_key(*key)) {
            return Err(Problem {
                field,
                text: Self::say("rule_where", &[number]),
            });
        }
        Ok(Value::Object(cleaned))
    }

    fn rule_scope(
        rule: &Value,
        field: &str,
        number: &str,
        groups: &Map<String, Value>,
    ) -> Result<Map<String, Value>, Problem> {
        let mut cleaned = Map::new();
        for key in SCOPE_KEYS {
            let text = Self::text_of(&rule[key]);
            if !text.is_empty() {
                cleaned.insert(key.into(), json!(text));
            }
        }
        let fail = |text: String| Problem {
            field: field.into(),
            text,
        };
        if cleaned.contains_key("author") && cleaned.contains_key("group") {
            return Err(fail(Self::say("rule_both", &[number])));
        }
        if let Some(group) = cleaned.get("group").and_then(Value::as_str) {
            if !groups.contains_key(group) {
                return Err(fail(Self::say("rule_group", &[number, group])));
            }
        }
        if let Some(author) = cleaned.get("author").and_then(Value::as_str) {
            if !pattern::LOGIN.fits(author) {
                return Err(fail(Self::say("rule_login", &[number, author])));
            }
        }
        Ok(cleaned)
    }

    fn rule_changes(
        rule: &Value,
        field: &str,
        number: &str,
        cleaned: &mut Map<String, Value>,
    ) -> Result<(), Problem> {
        if !Defaults::empty(&rule["review_level"]) {
            match rule["review_level"]
                .as_str()
                .filter(|level| LEVEL_NAMES.contains(level))
            {
                Some(level) => cleaned.insert("review_level".into(), json!(level)),
                None => {
                    return Err(Problem {
                        field: field.into(),
                        text: Self::say("rule_level", &[number]),
                    });
                }
            };
        }
        for key in RULE_SWITCHES {
            if let Some(on) = rule[key].as_bool() {
                cleaned.insert(key.into(), json!(on));
            }
        }
        if !RULE_KEYS.iter().any(|key| cleaned.contains_key(*key)) {
            return Err(Problem {
                field: field.into(),
                text: Self::say("rule_sets", &[number]),
            });
        }
        Ok(())
    }

    pub fn repo_problem(repo: &str, name: &str, host: &str, names: &[String]) -> Option<String> {
        if !pattern::REPO.fits(repo) {
            return Some(Self::say("repo", &[]));
        }
        if !pattern::NAME.fits(name) || names.iter().any(|taken| taken == name) {
            return Some(Self::say("repo_name", &[]));
        }
        (!host.is_empty() && !pattern::HOST.fits(host)).then(|| Self::say("repo_host", &[]))
    }
}

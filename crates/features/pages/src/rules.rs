//! Settings' Rules as rows: a rule is a row (repo, a login or a group, how its PRs are reviewed and three switches), the
//! rows are listed the most specific on top and, inside one kind, the higher wins. The form posts the rows one after
//! the other (`rules.new` starts each); config.json keeps them lowest first.
use prw_settings::effective;
use serde_json::{json, Map, Value};

/// The fields of a row in the order the form posts them, after `rules.new`.
pub const FIELDS: [&str; 6] = [
    "repo",
    "who",
    "review_level",
    "auto_approve",
    "suggest_conflicts",
    "investigate_checks",
];
const SWITCHES: [&str; 3] = ["auto_approve", "suggest_conflicts", "investigate_checks"];

#[derive(Clone, Default, PartialEq)]
pub struct Row {
    pub repo: String,
    pub who: String,
    pub level: String,
    /// `auto_approve`, `suggest_conflicts`, `investigate_checks`: "", "on" or "off".
    pub switches: [String; 3],
    /// Added in this form and not saved yet: it goes on top of its kind.
    pub new: bool,
}

impl Row {
    fn blank(&self) -> bool {
        self.repo.is_empty()
            && self.who.is_empty()
            && self.level.is_empty()
            && self.switches.iter().all(String::is_empty)
    }

    /// The row as Save keeps it: a switch a level does not use is left out (Not reviewed sets nothing more, Comments
    /// only never approves).
    fn settled(&self) -> Row {
        let mut row = self.clone();
        for (at, key) in SWITCHES.iter().enumerate() {
            if self.level == "none" || (*key == "auto_approve" && self.level == "comments") {
                row.switches[at].clear();
            }
        }
        row
    }

    pub fn rank(&self, groups: &Value) -> i64 {
        let author = if self.who.is_empty() {
            0
        } else if groups.get(&self.who).is_some() {
            2
        } else {
            3
        };
        author + i64::from(!self.repo.is_empty()) * if author > 0 { 2 } else { 1 }
    }
}

fn tri(rule: &Value, key: &str) -> String {
    match rule[key].as_bool() {
        Some(true) => "on".into(),
        Some(false) => "off".into(),
        None => String::new(),
    }
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or("").trim().to_string()
}

fn of_rule(rule: &Value) -> Row {
    Row {
        repo: text(&rule["repo"]),
        who: [text(&rule["group"]), text(&rule["author"])]
            .into_iter()
            .find(|w| !w.is_empty())
            .unwrap_or_default(),
        level: text(&rule["review_level"]),
        switches: SWITCHES.map(|key| tri(rule, key)),
        new: false,
    }
}

/// The saved rules as the page lists them: the most specific kind on top, inside a kind the last one first.
pub fn listed(raw: &Value) -> Vec<Row> {
    let mut rules: Vec<(i64, usize, Row)> = raw["rules"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|rule| rule.is_object())
        .enumerate()
        .map(|(at, rule)| (prw_settings::rows::Rows::rank(rule), at, of_rule(rule)))
        .collect();
    rules.sort_by_key(|(rank, at, _)| (std::cmp::Reverse(*rank), std::cmp::Reverse(*at)));
    rules.into_iter().map(|(_, _, row)| row).collect()
}

/// The rows a form posted (`rules.*` pairs in page order); each starts at its `rules.new`.
pub fn posted(pairs: &[(String, String)]) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for (key, value) in pairs {
        let Some(name) = key.strip_prefix("rules.") else {
            continue;
        };
        if name == "new" {
            rows.push(Row {
                new: value == "1",
                ..Row::default()
            });
            continue;
        }
        let (Some(row), Some(at)) = (rows.last_mut(), FIELDS.iter().position(|f| *f == name))
        else {
            continue;
        };
        let value = value.trim().to_string();
        match at {
            0 => row.repo = value,
            1 => row.who = value.trim_start_matches('@').to_string(),
            2 => row.level = value,
            _ => row.switches[at - 3] = value,
        }
    }
    rows
}

/// Rows as the one text a part holds (JSON), blanks and all.
pub fn to_text(rows: &[Row]) -> String {
    Value::Array(rows.iter().map(|row| row.to_value()).collect()).to_string()
}

pub fn from_text(text: &str) -> Vec<Row> {
    serde_json::from_str::<Vec<Value>>(text)
        .unwrap_or_default()
        .iter()
        .map(|one| Row {
            repo: self::text(&one["repo"]),
            who: self::text(&one["who"]),
            level: self::text(&one["level"]),
            switches: SWITCHES.map(|key| self::text(&one[key])),
            new: one["new"] == json!(true),
        })
        .collect()
}

impl Row {
    fn to_value(&self) -> Value {
        json!({"repo": self.repo, "who": self.who, "level": self.level, "auto_approve": self.switches[0],
            "suggest_conflicts": self.switches[1], "investigate_checks": self.switches[2], "new": self.new})
    }
}

/// What two lists of rows mean, to compare them: no blank rows, no switch a level does not use, nothing about newness.
pub fn canon(text: &str) -> String {
    let rows: Vec<Row> = from_text(text)
        .iter()
        .filter(|row| !row.blank())
        .map(|row| Row {
            new: false,
            ..row.settled()
        })
        .collect();
    to_text(&rows)
}

/// The rules for config.json, lowest first, and for each the position of its row in `rows`: a kind by kind, a new
/// row on top of its kind.
pub fn config_rules(rows: &[Row], groups: &Value) -> Vec<(Value, usize)> {
    let mut ranked: Vec<(i64, usize)> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| !row.blank())
        .map(|(at, row)| (row.rank(groups), at))
        .collect();
    // the page's order of one kind, top to bottom: new rows first; config.json keeps it the other way round
    ranked.sort_by_key(|(rank, at)| {
        (
            *rank,
            std::cmp::Reverse(!rows[*at].new),
            std::cmp::Reverse(*at),
        )
    });
    ranked
        .into_iter()
        .map(|(_, at)| (rule_of(&rows[at].settled(), groups), at))
        .collect()
}

fn rule_of(row: &Row, groups: &Value) -> Value {
    let mut rule = Map::new();
    if !row.repo.is_empty() {
        rule.insert("repo".into(), json!(row.repo));
    }
    if !row.who.is_empty() {
        let key = if groups.get(&row.who).is_some() {
            "group"
        } else {
            "author"
        };
        rule.insert(key.into(), json!(row.who));
    }
    if !row.level.is_empty() {
        rule.insert("review_level".into(), json!(row.level));
    }
    for (at, key) in SWITCHES.iter().enumerate() {
        if !row.switches[at].is_empty() {
            rule.insert((*key).into(), json!(row.switches[at] == "on"));
        }
    }
    Value::Object(rule)
}

/// The four groups of the list, the most specific on top: (key, title, its line, the ranks it holds).
pub const GROUPS: [(&str, &str, &str, [i64; 2]); 3] = [
    (
        "pair",
        "Repo + author",
        "wins over everything below",
        [5, 4],
    ),
    (
        "authors",
        "Authors",
        "wins over Each repo and Everyone · a login above a group",
        [3, 2],
    ),
    ("repo", "Each repo", "wins over Everyone", [1, 1]),
];

/// Where each posted row sits in the list: its kind's group, a new rule too once its words say which kind it is; a row
/// with neither a repo, a login nor a group waits under the list.
pub fn zone(row: &Row, groups: &Value) -> usize {
    let rank = row.rank(groups);
    if rank == 0 {
        return GROUPS.len();
    }
    GROUPS
        .iter()
        .position(|(_, _, _, ranks)| ranks.contains(&rank))
        .unwrap_or(GROUPS.len())
}

/// Why a rule of one kind may not be dropped among another's, for the drag: `{"5>1": "..."}`.
pub fn refusals() -> Value {
    let mut all = Map::new();
    for from in 1..=5 {
        for to in 0..=5 {
            if from != to {
                all.insert(format!("{from}>{to}"), json!(effective::refused(from, to)));
            }
        }
    }
    Value::Object(all)
}

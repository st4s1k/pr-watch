use num_traits::ToPrimitive;
use std::collections::HashSet;

use serde_json::{json, Value};

const KEY_DROP: f64 = 14.0;
const KEY_LINE: f64 = 13.0;
const KEY_ROOM: f64 = 4.0;

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or("")
}

pub fn id(part: &str, state: &str) -> String {
    format!("{part}:{state}")
}

pub struct Lit<'a> {
    pub map: &'a Value,
    pub at: i64,
}

impl Lit<'_> {
    pub fn route(&self) -> Vec<(String, String, String)> {
        let rows = |row: &Value| {
            (
                text(row, "part").to_string(),
                text(row, "state").to_string(),
                text(row, "label").to_string(),
            )
        };
        let now = &self.map["now"];
        std::iter::once(now)
            .filter(|now| now.is_object())
            .chain(self.map["toGo"].as_array().into_iter().flatten())
            .map(rows)
            .collect()
    }

    pub fn way(&self, scene: &mut Value, tone: &str) {
        let done: HashSet<String> = self.map["done"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| id(text(row, "table"), text(row, "state")))
            .collect();
        let way = self.route();
        let now = way.first().map(|(part, state, _)| id(part, state));
        let ahead: HashSet<String> = way
            .iter()
            .skip(1)
            .map(|(part, state, _)| id(part, state))
            .collect();
        let goes: HashSet<String> = way
            .windows(2)
            .map(|pair| format!("{}:{}>{}", pair[1].0, pair[0].1, pair[1].1))
            .collect();
        let taken: HashSet<&str> = self.map["taken"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        scene["tone"] = json!(tone);
        let until_note = Some(text(&self.map["now"], "until"))
            .filter(|until| !until.is_empty())
            .map(|until| format!("until {}", when(until, self.at)));
        for one in scene["boxes"].as_array_mut().into_iter().flatten() {
            let name = text(one, "id").to_string();
            let mark = if Some(&name) == now.as_ref() {
                "now"
            } else if done.contains(&name) {
                "done"
            } else if ahead.contains(&name) {
                "go"
            } else {
                "off"
            };
            one["mark"] = json!(mark);
            if mark == "now" {
                if let Some(reopen) = &until_note {
                    one["notes"] = json!([reopen]);
                }
            }
            let said = self.say(one, &way);
            one["say"] = json!(said);
        }
        for arrow in scene["arrows"].as_array_mut().into_iter().flatten() {
            let moves: Vec<&str> = arrow["moves"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let mark = if moves.iter().any(|one| taken.contains(one)) {
                "done"
            } else if moves.iter().any(|one| goes.contains(*one)) {
                "go"
            } else {
                "off"
            };
            arrow["mark"] = json!(mark);
        }
    }

    pub fn story(&self, scene: &mut Value) {
        scene["tone"] = json!("");
        let subtasks: Vec<&Value> = self.map["subtasks"]
            .as_array()
            .into_iter()
            .flatten()
            .collect();
        let mut low = 0.0_f64;
        for one in scene["boxes"].as_array_mut().into_iter().flatten() {
            let name = text(one, "id").to_string();
            let keys: Vec<&str> = subtasks
                .iter()
                .filter(|sub| sub["state"].is_string() && id("step", text(sub, "state")) == name)
                .map(|sub| text(sub, "key"))
                .collect();
            let (bottom, count) = (
                one["y"].as_f64().unwrap_or(0.0) + one["h"].as_f64().unwrap_or(0.0),
                keys.len(),
            );
            if count > 0 {
                low = low.max(
                    bottom
                        + KEY_DROP
                        + KEY_LINE * (count - 1).to_f64().unwrap_or_default()
                        + KEY_ROOM,
                );
            }
            one["mark"] = json!(if count > 0 { "holds" } else { "plain" });
            one["keys"] = json!(keys);
        }
        for arrow in scene["arrows"].as_array_mut().into_iter().flatten() {
            arrow["mark"] = json!("plain");
        }
        let view = scene["view"]
            .as_array()
            .map(|view| view.iter().filter_map(Value::as_f64).collect::<Vec<_>>());
        if let Some([left, top, width, height]) = view.as_deref() {
            let height = height.max(low - top);
            scene["view"] = json!([left, top, width, height]);
        }
    }

    fn say(&self, one: &Value, way: &[(String, String, String)]) -> String {
        let name = text(one, "id");
        let at = way
            .iter()
            .position(|(part, state, _)| id(part, state) == name);
        let row = self.map["done"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|row| id(text(row, "table"), text(row, "state")) == name);
        let now = &self.map["now"];
        let times = row.map_or(0, |row| row["count"].as_u64().unwrap_or(0));
        let parts: Vec<String> = match (at, row) {
            (Some(0), _) => vec![
                "now".to_string(),
                Some(text(now, "since"))
                    .filter(|since| !since.is_empty())
                    .map_or(String::new(), |since| {
                        format!("since {}", when(since, self.at))
                    }),
                text(now, "words").to_string(),
            ],
            (_, Some(row)) => vec![
                when(text(row, "last"), self.at),
                text(row, "by").to_string(),
                text(row, "why").to_string(),
                if times > 1 {
                    format!("{times} times")
                } else {
                    String::new()
                },
            ],
            (Some(n), None) => vec![format!("next, after {}", way[n - 1].2)],
            (None, None) => std::iter::once(text(one, "owner"))
                .chain(
                    one["notes"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str),
                )
                .map(str::to_string)
                .collect(),
        };
        let said = parts
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        if said.is_empty() && at.is_none() && row.is_none() {
            "not on its way".into()
        } else {
            said
        }
    }
}

pub fn when(stamp: &str, now: i64) -> String {
    prw_types::clock::parse(stamp).map_or(String::new(), |secs| prw_types::clock::when(secs, now))
}

//! Lights a Stages picture for the native window (`ui/statemap/maplit.js` for the web page): which boxes are done, now,
//! still to go or off the way, which arrows were taken, which are still to go, and, on a story, which boxes hold a
//! subtask. The marks are words (`done`, `now`, `go`, `off`, `holds`, `plain`) the window colours; nothing here is a colour.
//! A story's picture keeps every box and arrow readable: it has no `off`.
use std::collections::HashSet;

use serde_json::{json, Value};

/// Pixels under a box to its first subtask key, and between two keys.
const KEY_DROP: f64 = 14.0;
const KEY_LINE: f64 = 13.0;
/// The room under the last key.
const KEY_ROOM: f64 = 4.0;

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or("")
}

/// The page's name of a state's box: `part:word`.
pub fn id(part: &str, state: &str) -> String {
    format!("{part}:{state}")
}

/// A picture and the map answer that lights it.
pub struct Lit<'a> {
    pub map: &'a Value,
    /// The moment the words are said at, in seconds.
    pub at: i64,
}

impl Lit<'_> {
    /// The way still ahead: the state the PR or ticket is in, then each state to go, as (part, word, label).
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

    /// Lights `scene` for the PR or ticket the map says: boxes done, now, to go and off, arrows taken, to go and off. `tone` is
    /// the colour of the now box (`waits`, `run` or `merged`).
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

    /// Lights `scene` for a story: each box that holds a subtask's step shows the subtask's key under it, one to a line,
    /// and the picture grows tall enough for every key. Every box and arrow stays plain: nothing is faint.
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
                low = low.max(bottom + KEY_DROP + KEY_LINE * (count - 1) as f64 + KEY_ROOM);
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

    /// What a hovered box says: `now`, since when and what it waits for; its kept move when done (when, by, why and how
    /// often); `next, after <state>` to go; else its owner and notes.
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

/// A kept time as the page says it: "14:41", "yesterday 14:41". Empty for none.
pub fn when(stamp: &str, now: i64) -> String {
    prw_core::clock::parse(stamp).map_or(String::new(), |secs| prw_core::clock::when(secs, now))
}

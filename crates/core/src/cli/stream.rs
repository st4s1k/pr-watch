use serde_json::{Map, Value};

use super::streamusage::StreamUsage;

const HEX: [char; 16] = [
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'a', 'b', 'c', 'd', 'e', 'f',
];

const KIND: &[(&str, &str)] = &[
    ("Read", "read"),
    ("Edit", "edit"),
    ("Write", "write"),
    ("MultiEdit", "edit"),
    ("Bash", "run"),
    ("Grep", "search"),
    ("Glob", "find"),
    ("Agent", "agent"),
    ("Task", "agent"),
    ("TodoWrite", "plan"),
    ("WebFetch", "fetch"),
];
const FILES: &[&str] = &["Read", "Edit", "Write", "MultiEdit"];
const AGY_KIND: &[(&str, &str)] = &[
    ("run_command", "run"),
    ("schedule", "schedule"),
    ("view_file", "read"),
    ("read_file", "read"),
    ("list_dir", "read"),
    ("edit_file", "edit"),
    ("write_file", "edit"),
    ("replace_file_content", "edit"),
    ("multi_replace_file_content", "edit"),
    ("write_to_file", "edit"),
    ("sed_file", "edit"),
    ("grep_search", "search"),
    ("find_by_name", "find"),
];
const AGY_WHAT: &[&str] = &[
    "CommandLine",
    "Path",
    "AbsolutePath",
    "TargetFile",
    "File",
    "Query",
    "Pattern",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamStep {
    pub kind: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StreamEvent {
    pub session_id: Option<String>,
    pub init: bool,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub api_key_source: Option<String>,
    pub steps: Vec<StreamStep>,
    pub tokens_delta: Option<f64>,
    pub tokens_total: Option<f64>,
    pub result: Option<String>,
    pub cost_usd: Option<f64>,
    pub turns: Option<u64>,
    pub usage: Option<StreamUsage>,
}

impl StreamEvent {
    pub(crate) fn parse_claude(line: &str, parent: &str) -> Option<Self> {
        let Value::Object(event) = serde_json::from_str::<Value>(line).ok()? else {
            return None;
        };
        if Self::is_agy(&event) {
            return None;
        }
        let mut out = Self {
            session_id: event
                .get("session_id")
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty())
                .map(String::from),
            ..Self::default()
        };
        let kind = (
            event.get("type").and_then(Value::as_str),
            event.get("subtype").and_then(Value::as_str),
        );
        if kind == (Some("system"), Some("init")) {
            out.init = true;
            let field = |name: &str| {
                event
                    .get(name)
                    .filter(|v| !v.is_null() && v.as_str() != Some(""))
                    .map(Self::py_str)
            };
            out.model = field("model");
            out.effort = field("effort");
            out.api_key_source = field("apiKeySource");
        }
        match kind.0 {
            Some("assistant") => out.steps = Self::claude_steps(&event, parent),
            Some("result") => {
                out.result = Some(if Self::truthy(event.get("result")) {
                    Self::text(event.get("result"))
                } else {
                    String::new()
                });
                out.cost_usd = event.get("total_cost_usd").and_then(Value::as_f64);
                out.turns = event.get("num_turns").and_then(Value::as_u64);
                out.usage = StreamUsage::claude(event.get("modelUsage"), event.get("usage"));
            }
            _ => {}
        }
        Some(out)
    }

    pub(crate) fn parse_agy(line: &str, parent: &str) -> Option<Self> {
        let Value::Object(event) = serde_json::from_str::<Value>(line).ok()? else {
            return None;
        };
        if !Self::is_agy(&event) {
            return None;
        }
        let kind = event.get("event").and_then(Value::as_str).unwrap_or("");
        let got = match kind {
            "result" => Self::record(event.get("result")),
            "init" => &event,
            _ => Self::record(event.get("step_update")),
        };
        let mut out = Self {
            session_id: got
                .get("conversation_id")
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty())
                .map(String::from),
            init: kind == "init",
            ..Self::default()
        };
        if kind == "step_update" {
            if let Some(step) = Self::agy_step(&event, parent) {
                out.steps.push(step);
            }
            out.tokens_delta = Self::record(event.get("step_update"))
                .get("usage")
                .and_then(|u| u.get("total_tokens"))
                .and_then(Value::as_f64);
        }
        if kind == "result" {
            out.turns = got.get("num_turns").and_then(Value::as_u64);
            out.usage = StreamUsage::agy(got.get("usage"));
            out.tokens_total = Some(
                got.get("usage")
                    .and_then(|u| u.get("total_tokens"))
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0),
            );
            out.result = Some(if Self::truthy(got.get("response")) {
                Self::text(got.get("response"))
            } else {
                String::new()
            });
        }
        Some(out)
    }

    fn is_agy(event: &Map<String, Value>) -> bool {
        event.get("event").is_some_and(Value::is_string) && !event.contains_key("type")
    }

    fn py_json(value: &Value) -> String {
        match value {
            Value::Null => "null".into(),
            Value::String(s) => {
                let mut out = String::from("\"");
                for c in s.chars() {
                    match c {
                        '"' => out.push_str("\\\""),
                        '\\' => out.push_str("\\\\"),
                        '\n' => out.push_str("\\n"),
                        '\r' => out.push_str("\\r"),
                        '\t' => out.push_str("\\t"),
                        '\x08' => out.push_str("\\b"),
                        '\x0c' => out.push_str("\\f"),
                        ' '..='~' => out.push(c),
                        _ => {
                            let mut units = [0u16; 2];
                            for u in c.encode_utf16(&mut units) {
                                out.push_str("\\u");
                                for shift in [12u32, 8, 4, 0] {
                                    out.push(HEX[usize::from((*u >> shift) & 0x0f)]);
                                }
                            }
                        }
                    }
                }
                out + "\""
            }
            Value::Array(a) => format!(
                "[{}]",
                a.iter().map(Self::py_json).collect::<Vec<_>>().join(", ")
            ),
            Value::Object(o) => format!(
                "{{{}}}",
                o.iter()
                    .map(|(k, v)| format!(
                        "{}: {}",
                        Self::py_json(&Value::String(k.clone())),
                        Self::py_json(v)
                    ))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            other => other.to_string(),
        }
    }

    fn py_str(value: &Value) -> String {
        match value {
            Value::String(s) => s.clone(),
            Value::Bool(b) => if *b { "True" } else { "False" }.into(),
            Value::Null => "None".into(),
            Value::Number(n) => n.to_string(),
            other => Self::py_json(other),
        }
    }

    fn truthy(v: Option<&Value>) -> bool {
        match v {
            None | Some(Value::Null | Value::Bool(false)) => false,
            Some(Value::String(s)) => !s.is_empty(),
            Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
            Some(_) => true,
        }
    }

    fn text(v: Option<&Value>) -> String {
        match v {
            None | Some(Value::Null) => String::new(),
            Some(v) => Self::py_str(v),
        }
    }

    fn record(v: Option<&Value>) -> &Map<String, Value> {
        static NONE: std::sync::LazyLock<Map<String, Value>> = std::sync::LazyLock::new(Map::new);
        v.and_then(Value::as_object).unwrap_or(&NONE)
    }

    fn cut(text: &str, n: usize) -> String {
        text.chars().take(n).collect()
    }

    fn js_trim(text: &str) -> &str {
        text.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
    }

    fn kind_of(table: &[(&str, &str)], name: &str) -> String {
        table.iter().find(|(n, _)| *n == name).map_or_else(
            || Self::cut(&name.to_lowercase(), 6),
            |(_, k)| (*k).to_string(),
        )
    }

    fn what(tool: &str, given: &Map<String, Value>, parent: &str) -> String {
        let field = |k: &str| Self::text(given.get(k));
        if FILES.contains(&tool) {
            return field("file_path").replace(&format!("{parent}/"), "");
        }
        let either = |first: String, second: String| if first.is_empty() { second } else { first };
        match tool {
            "Bash" => either(field("description"), field("command")),
            "Grep" | "Glob" => {
                let path = if Self::truthy(given.get("path")) {
                    field("path")
                } else {
                    String::new()
                };
                format!("{} {}", field("pattern"), path).trim().to_string()
            }
            "Agent" | "Task" => either(field("description"), Self::cut(&field("prompt"), 80)),
            _ => Self::cut(&Self::py_json(&Value::Object(given.clone())), 120),
        }
    }

    fn claude_steps(event: &Map<String, Value>, parent: &str) -> Vec<StreamStep> {
        let blocks = Self::record(event.get("message"))
            .get("content")
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice);
        let mut steps = Vec::new();
        for block in blocks.iter().filter_map(Value::as_object) {
            match block.get("type").and_then(Value::as_str) {
                Some("tool_use") => {
                    let name = block
                        .get("name")
                        .filter(|n| !n.is_null())
                        .map_or("tool".to_string(), Self::py_str);
                    steps.push(StreamStep {
                        kind: Self::kind_of(KIND, &name),
                        text: Self::what(
                            &Self::text(block.get("name")),
                            Self::record(block.get("input")),
                            parent,
                        ),
                    });
                }
                Some("thinking")
                    if !Self::js_trim(&Self::text(block.get("thinking"))).is_empty() =>
                {
                    steps.push(StreamStep {
                        kind: "think".into(),
                        text: Self::text(block.get("thinking")),
                    });
                }
                Some("text") if !Self::js_trim(&Self::text(block.get("text"))).is_empty() => {
                    steps.push(StreamStep {
                        kind: "note".into(),
                        text: Self::text(block.get("text")),
                    });
                }
                _ => {}
            }
        }
        steps
    }

    fn agy_step(event: &Map<String, Value>, parent: &str) -> Option<StreamStep> {
        let u = Self::record(event.get("step_update"));
        if u.get("step_type").and_then(Value::as_str) != Some("tool")
            || u.get("state").and_then(Value::as_str) != Some("ACTIVE")
        {
            return None;
        }
        let given = Self::record(Self::record(u.get("tool_info")).get("parameters"));
        let name = Self::text(u.get("tool_name"));
        let text = match AGY_WHAT.iter().find(|k| Self::truthy(given.get(**k))) {
            Some(k) => {
                let raw = Self::text(given.get(*k));
                let unlinked = prw_types::hostpath::HostPath::from_file_uri(
                    prw_types::System::current(),
                    &raw,
                )
                .unwrap_or(raw);
                unlinked.replace(&format!("{parent}/"), "")
            }
            None => Self::cut(&Self::py_json(&Value::Object(given.clone())), 120),
        };
        Some(StreamStep {
            kind: Self::kind_of(AGY_KIND, &name),
            text,
        })
    }
}

use crate::cmds::devhome::DevHome;
use crate::hookspan::HookSpan;
use num_traits::ToPrimitive;
use serde_json::{json, Map, Value};
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

const FIRST_MB: f64 = 5.0;
const STEP_MB: f64 = 5.0;

pub struct SizeReminder;

impl SizeReminder {
    pub fn reminder(size_mb: f64, last: Option<f64>, topics: &str) -> Option<String> {
        if size_mb < FIRST_MB || last.is_some_and(|l| size_mb < l + STEP_MB) {
            return None;
        }
        Some(format!(
            "This session's transcript is {size_mb:.0} MB without pictures (the limit is {FIRST_MB:.0} MB, then every {STEP_MB:.0} MB more): \
    every reply rereads it. Before answering, save progress so nothing is lost: what is in flight and what \
    waits for the maintainer into the open topic's file {topics}/<name>.md, \
    and memory for anything settled. Then, at the first point where the open topic waits only on agents or \
    on the maintainer, run /handover yourself (never ask the maintainer to type it) and say in one line where \
    the notes are."
        ))
    }

    fn image_data_bytes(value: &Value) -> u64 {
        match value {
            Value::Object(map) => {
                if map.get("type").and_then(Value::as_str) == Some("image") {
                    let source = map.get("source").and_then(Value::as_object);
                    let is_base64 = source.and_then(|s| s.get("type")).and_then(Value::as_str)
                        == Some("base64");
                    if is_base64 {
                        return source
                            .and_then(|s| s.get("data"))
                            .and_then(Value::as_str)
                            .map_or(0, |d| d.len() as u64);
                    }
                }
                map.values().map(Self::image_data_bytes).sum()
            }
            Value::Array(items) => items.iter().map(Self::image_data_bytes).sum(),
            _ => 0,
        }
    }

    fn text_mb(path: &Path) -> f64 {
        let file_bytes = fs::metadata(path).map_or(0, |m| m.len());
        let file_mb = file_bytes.to_f64().unwrap_or_default() / 1e6;
        if file_mb < FIRST_MB {
            return file_mb;
        }
        let Ok(file) = fs::File::open(path) else {
            return file_mb;
        };
        let mut reader = BufReader::new(file);
        let mut line = Vec::new();
        let mut image_bytes = 0u64;
        loop {
            line.clear();
            match reader.read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if let Ok(text) = std::str::from_utf8(&line) {
                        if text.contains("\"image\"") {
                            if let Ok(val) = serde_json::from_str::<Value>(text) {
                                image_bytes =
                                    image_bytes.saturating_add(Self::image_data_bytes(&val));
                            }
                        }
                    }
                }
            }
        }
        file_bytes
            .saturating_sub(image_bytes)
            .to_f64()
            .unwrap_or_default()
            / 1e6
    }

    fn output(note: &str, agy: bool) -> String {
        crate::devchat::DevChat::context_output(agy, "UserPromptSubmit", note).to_string()
    }

    fn payload() -> Option<Value> {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text).ok()?;
        serde_json::from_str(&text).ok()
    }

    fn remind(tools: &Path, hook: &Value) -> Option<String> {
        if !crate::devchat::DevChat::is(hook) {
            return None;
        }
        let path = crate::devchat::DevChat::transcript_path(hook).unwrap_or_default();
        let session_id = crate::devchat::DevChat::session_id(hook);
        let session = session_id
            .as_ref()
            .map_or("", prw_types::ConversationId::as_str);
        let size_mb = if path.is_empty() {
            0.0
        } else {
            Self::text_mb(Path::new(&path))
        };
        if size_mb < FIRST_MB {
            return None;
        }
        let file = DevHome::of(tools).join("state/.session-size-reminded.json");
        let mut state: Map<String, Value> = fs::read_to_string(&file)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let note = Self::reminder(
            size_mb,
            state.get(session).and_then(Value::as_f64),
            &DevHome::of(tools).join("topics").to_string_lossy(),
        )?;
        state.insert(session.to_string(), json!(size_mb));
        fs::write(&file, Value::Object(state).to_string()).ok()?;
        Some(Self::output(&note, crate::devchat::DevChat::is_agy(hook)))
    }

    pub fn main(tools: &Path) -> i32 {
        let hook = Self::payload();
        let span = HookSpan::open("size-reminder", hook.as_ref());
        let said = hook.and_then(|hook| Self::remind(tools, &hook));
        span.verdict(if said.is_some() { "remind" } else { "pass" });
        if let Some(said) = said {
            println!("{said}");
        }
        0
    }
}

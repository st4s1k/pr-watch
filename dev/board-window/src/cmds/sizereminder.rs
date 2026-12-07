use crate::cmds::devhome::DevHome;
use num_traits::ToPrimitive;
use serde_json::{json, Map, Value};
use std::fs;
use std::io::Read;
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
            "This session's transcript is {size_mb:.0} MB (the limit is {FIRST_MB:.0} MB, then every {STEP_MB:.0} MB more): \
    every reply rereads it. Before answering, save progress so nothing is lost: what is in flight and what \
    waits for the maintainer into the open topic's file {topics}/<name>.md, \
    and memory for anything settled. Then, at the first point where the open topic waits only on agents or \
    on the maintainer, run /handover yourself (never ask the maintainer to type it) and say in one line where \
    the notes are."
        ))
    }

    fn output(note: &str, agy: bool) -> String {
        crate::devchat::DevChat::context_output(agy, "UserPromptSubmit", note).to_string()
    }

    fn remind(tools: &Path) -> Option<String> {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text).ok()?;
        let hook: Value = serde_json::from_str(&text).ok()?;
        if !crate::devchat::DevChat::is(&hook) {
            return None;
        }
        let path = crate::devchat::DevChat::transcript_path(&hook).unwrap_or_default();
        let session_id = crate::devchat::DevChat::session_id(&hook);
        let session = session_id
            .as_ref()
            .map_or("", prw_types::ConversationId::as_str);
        let size_mb = if path.is_empty() {
            0.0
        } else {
            fs::metadata(&path).map_or(0.0, |m| m.len().to_f64().unwrap_or_default() / 1e6)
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
        Some(Self::output(&note, crate::devchat::DevChat::is_agy(&hook)))
    }

    pub fn main(tools: &Path) -> i32 {
        if let Some(said) = Self::remind(tools) {
            println!("{said}");
        }
        0
    }
}

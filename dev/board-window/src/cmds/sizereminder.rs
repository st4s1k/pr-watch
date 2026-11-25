// `prw-dev run session-size-reminder`: a UserPromptSubmit hook for sessions opened in the pr-watch clone. When this
// session's transcript passes 5 MB it adds one reminder to Claude's context: save progress first (the open topic's file
// in dev/topics/, memory), then Claude runs /handover itself and never asks the maintainer to type it. Again only after
// 5 MB more. Never blocks, always exit 0. The maintainer (2026-10-04): "remind me to clear the chat ... from time to time,
// have a limit of some kind ... but before suggesting always save progress somewhere, so that info isn't lost".
// It reads the hook's JSON on stdin, the transcript's size and what was said
// before (state/.session-size-reminded.json: each session's size when last reminded).
use crate::cmds::devhome::DevHome;
use serde_json::{json, Map, Value};
use std::fs;
use std::io::Read;
use std::path::Path;

const FIRST_MB: f64 = 5.0;
const STEP_MB: f64 = 5.0;

/// The reminder of a chat's size, as one type
pub struct SizeReminder;

impl SizeReminder {
    /// The reminder for a transcript of `size_mb`, last reminded at `last` MB (none: never); none when none is due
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

    /// What the hook prints: the reminder as context for Claude
    fn output(note: &str) -> String {
        json!({ "hookSpecificOutput": { "hookEventName": "UserPromptSubmit", "additionalContext": note } }).to_string()
    }

    /// The hook's one run: what to print, if anything. Anything failing: nothing
    fn remind(tools: &Path) -> Option<String> {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text).ok()?;
        let hook: Value = serde_json::from_str(&text).ok()?;
        if !crate::devchat::DevChat::is(&hook) {
            return None; // a worker tab is cleared by message, never asked to hand over
        }
        let path = hook["transcript_path"].as_str().unwrap_or("");
        let session = hook["session_id"].as_str().unwrap_or("");
        let size_mb = if path.is_empty() {
            0.0
        } else {
            fs::metadata(path).map_or(0.0, |m| m.len() as f64 / 1e6)
        }; // no such transcript: 0
        if size_mb < FIRST_MB {
            return None;
        }
        let file = DevHome::of(&tools).join("state/.session-size-reminded.json");
        let mut state: Map<String, Value> = fs::read_to_string(&file)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let note = Self::reminder(
            size_mb,
            state.get(session).and_then(Value::as_f64),
            &DevHome::of(&tools).join("topics").to_string_lossy(),
        )?;
        state.insert(session.to_string(), json!(size_mb));
        fs::write(&file, Value::Object(state).to_string()).ok()?;
        Some(Self::output(&note))
    }

    /// The hook never blocks: exit 0
    pub fn main(tools: &Path) -> i32 {
        if let Some(said) = Self::remind(tools) {
            println!("{said}");
        }
        0
    }
}

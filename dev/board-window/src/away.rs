// The dev guard's third check (src/bin/dev-guard.rs): no quiz while the maintainer may be away. The chat once ended a
// turn with a quiz after the settle mod's "resume" and stood still for six hours while they slept (2026-11-06 02:50),
// and twice before that while they drove (2026-11-02, 2026-11-03). The rules lived only in memory notes.
use serde_json::Value;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// How much of the transcript's end is read: the turn's start is in it unless the turn is very long
const TAIL: u64 = 8 << 20;

/// The modes `prw-dev run mode` sets
pub const MODES: [&str; 2] = ["normal", "away"];

/// The file that says whether the maintainer is away
pub struct Away {
    pub file: PathBuf,
}

impl Away {
    /// `~/.pr-watch/dev-mode.json`, which `prw-dev run mode` writes
    pub fn here() -> Away {
        Away { file: PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".pr-watch/dev-mode.json") }
    }

    /// The reason to refuse this quiz, or None to let it pass
    pub fn refusal(&self, hook: &Value) -> Option<String> {
        if hook.get("tool_name")?.as_str()? != "AskUserQuestion" {
            return None;
        }
        let away = self.mode().map(|m| format!("mode {m}")).or_else(|| {
            let path = hook.get("transcript_path")?.as_str()?;
            started_by_resume(&tail(Path::new(path))?).then(|| "a resume turn".to_string())
        })?;
        Some(format!(
            "No quiz: the maintainer may be away ({away}). Take your Recommended pick when it can be undone, and say \"Went with <pick>, <why>\". Otherwise write a topic in dev/topics/ and go on; it is raised at normal."
        ))
    }

    /// The mode in the file when it is away, or night, remote or backpack from before the one away mode; None for normal
    /// (or the old off), no file or a file that is not JSON
    pub fn mode(&self) -> Option<String> {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&self.file).ok()?).ok()?;
        let mode = v.get("mode")?.as_str()?;
        ["away", "night", "remote", "backpack"].contains(&mode).then(|| mode.to_string())
    }
}

// The last TAIL bytes of the transcript, from the first whole line
fn tail(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(TAIL))).ok()?;
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Some(if len > TAIL { text.split_once('\n')?.1.to_string() } else { text })
}

// The turn's first row is the last user row that is not a tool result or a meta row: the settle mod's "resume"
// (origin plugin settle-mod), or a typed message. Anything not plainly the mod's resume counts as typed.
fn started_by_resume(transcript: &str) -> bool {
    let start = transcript.lines().rev().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find(|row| {
        row["type"] == "user" && row["isMeta"] != true && !has_tool_result(&row["message"]["content"])
    });
    start.is_some_and(|row| row["origin"]["name"] == "settle-mod" && row["message"]["content"].as_str().is_some_and(|c| c.contains("\nresume")))
}

fn has_tool_result(content: &Value) -> bool {
    content.as_array().is_some_and(|blocks| blocks.iter().any(|b| b["type"] == "tool_result"))
}

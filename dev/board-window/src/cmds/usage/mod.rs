// `prw-dev run usage --series`: the week every 15 minutes as JSON, for the devboard's chart (twin of usage/usage.ts
// series(); the item "The devboard's usage figures and its own eight commands run in Rust", part 3). It reads and writes
// the files the node run still writes each minute (usage/usage-*.json, state/usage-refill.json), by the same keys, so the
// two take turns. Its parts: plan.rs (Anthropic's numbers), logs.rs (the session logs), week.rs (the week's figure),
// series.rs (the points).
mod logs;
pub mod plan;
mod series;
mod week;

use jiff::tz::TimeZone;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const SECOND: i64 = 1000; // a moment and a span are ms
pub const MINUTE: i64 = 60 * SECOND;
pub const HOUR: i64 = 60 * MINUTE;
pub const DAY: i64 = 24 * HOUR;
pub const WEEK: i64 = 7 * DAY;

/// What the series reads: the tools folder (usage/, state/, sessions/), Claude Code's folder, this Mac's time zone and
/// Anthropic's numbers (null: no login; an error: the call failed)
pub struct World {
    pub tools: PathBuf,
    pub claude: PathBuf,
    pub tz: TimeZone,
    pub fetch: Box<dyn Fn() -> Result<Value, String>>,
}

impl World {
    pub fn real(tools: &Path) -> World {
        World { tools: tools.to_path_buf(), claude: crate::cmds::files::claude_dir(), tz: TimeZone::system(), fetch: Box::new(plan::fetch) }
    }

    /// A file of usage/
    pub fn usage(&self, name: &str) -> PathBuf {
        self.tools.join("usage").join(name)
    }

    /// A file of state/
    pub fn state(&self, name: &str) -> PathBuf {
        self.tools.join("state").join(name)
    }

    /// Claude Code's session logs
    pub fn projects(&self) -> PathBuf {
        self.claude.join("projects")
    }

    /// The JSON in a file; none when it is not there or not JSON
    pub fn json(&self, path: &Path) -> Option<Value> {
        serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
    }

    /// A moment from ISO words (this Mac's time when they name no zone), in ms
    pub fn moment(&self, text: &str) -> Option<i64> {
        crate::clock::iso(text, &self.tz)
    }

    /// A file written whole: its own temp file, then a rename (the node run and this one may write at once)
    pub fn put(&self, path: &Path, value: &Value) {
        let tmp = PathBuf::from(format!("{}.{}.tmp", path.display(), std::process::id()));
        let _ = std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")));
        let _ = crate::cmds::files::put(path, &tmp, &value.to_string());
    }
}

/// `usage --series` as the text it prints: the JSON, or `{}` with no figure to draw
pub fn series_text(w: &World, now: i64) -> String {
    series::series(w, now).unwrap_or_else(|| json!({})).to_string()
}

/// `prw-dev run usage --series`
pub fn run(tools: &Path) -> Result<String, String> {
    let now = jiff::Timestamp::now().as_millisecond();
    Ok(series_text(&World::real(tools), now))
}

// Which session is the dev chat: the one named pr-watch-dev (dev/memory/session-names.md). Its hooks sit in the
// clone's settings, so they run in every tab opened here; each asks `is` first and does nothing in another tab. On
// 2026-11-10 a cleared worker tab got the hand-over and the "resume" and pushed as the dev chat, and another put a
// quiz to the maintainer.
use serde_json::Value;

pub const NAME: &str = "pr-watch-dev";

/// The dev chat: the session named pr-watch-dev
pub struct DevChat;

impl DevChat {
    /// The session's name: the hook's own word for it (SessionStart and UserPromptSubmit carry one), else the last
    /// custom-title record of its transcript (named by the hook, else found by its session id); none for a chat nobody named
    pub fn name(hook: &Value) -> Option<String> {
        if let Some(title) = hook["session_title"].as_str() {
            return Some(title.to_string());
        }
        let log = std::fs::read_to_string(transcript_of(hook)?).ok()?;
        log.lines()
            .rev()
            .filter(|l| l.contains("\"custom-title\""))
            .find_map(|l| {
                let record: Value = serde_json::from_str(l).ok()?;
                (record["type"] == "custom-title")
                    .then(|| record["customTitle"].as_str().map(String::from))?
            })
    }

    /// Whether the hook runs in the dev chat
    pub fn is(hook: &Value) -> bool {
        Self::name(hook).as_deref() == Some(NAME)
    }
}

/// The transcript file: the hook's own path, else `~/.claude/projects/*/<session id>.jsonl` (a mod that was reloaded has no start)
fn transcript_of(hook: &Value) -> Option<std::path::PathBuf> {
    if let Some(path) = hook["transcript_path"].as_str() {
        return Some(path.into());
    }
    let id = hook["session_id"]
        .as_str()
        .filter(|i| !i.is_empty() && !i.contains(['/', '.']))?;
    let projects = std::path::Path::new(&std::env::var_os("HOME")?).join(".claude/projects");
    std::fs::read_dir(projects)
        .ok()?
        .flatten()
        .map(|d| d.path().join(format!("{id}.jsonl")))
        .find(|p| p.exists())
}

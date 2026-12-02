use serde_json::Value;

pub const NAME: &str = "pr-watch-dev";

pub struct DevChat;

impl DevChat {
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

    pub fn is(hook: &Value) -> bool {
        Self::name(hook).is_some_and(|name| Self::is_name(&name))
    }

    pub fn is_name(name: &str) -> bool {
        name == NAME
            || name
                .strip_prefix(NAME)
                .and_then(|rest| rest.strip_prefix('-'))
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    }
}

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

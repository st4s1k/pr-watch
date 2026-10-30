//! Claude Code's permission rules for prw's words: the rules a coding agent in auto mode needs to change PR Watch's
//! switches for you, and "Add them for me": into permissions.allow of ~/.claude/settings.json, after a backup.
use std::fs;
use std::path::{Path, PathBuf};

use prw_core::{clock, home};
use serde_json::{json, Value};

/// The rules, each as the line you paste (with its quotes).
pub fn rules() -> Vec<String> {
    std::env::current_exe()
        .map(|exe| vec![format!("\"Bash({}:*)\"", exe.to_string_lossy())])
        .unwrap_or_default()
}

fn claude_settings() -> Option<PathBuf> {
    home::user_dir().map(|dir| dir.join(".claude").join("settings.json"))
}

fn short(path: &Path) -> String {
    match home::user_dir().and_then(|dir| path.strip_prefix(dir).ok().map(Path::to_path_buf)) {
        Some(rest) => format!("~/{}", rest.to_string_lossy().replace('\\', "/")),
        None => path.to_string_lossy().into_owned(),
    }
}

/// POST /api/setup/rules: the rules in permissions.allow, keeping everything else in the file; a rule already there is
/// not added twice. A file that is not JSON, or not shaped as Claude Code's settings, is left as it is.
pub fn add(state_dir: &Path) -> Value {
    let wanted: Vec<String> = rules()
        .iter()
        .map(|rule| rule.trim_matches('"').to_string())
        .collect();
    let Some(path) = claude_settings() else {
        return json!({"ok": false, "status": "failed: no home folder", "message": "Not added: no home folder"});
    };
    let fail = |why: String| json!({"ok": false, "status": format!("failed: {why}"), "path": short(&path), "message": format!("Not added: {why}")});
    let mut settings: Value = match fs::read_to_string(&path) {
        Ok(text) => match serde_json::from_str(&text) {
            Ok(settings) => settings,
            Err(why) => return fail(format!("{} is not valid JSON ({why})", path.display())),
        },
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => json!({}),
        Err(why) => return fail(format!("{} is not valid JSON ({why})", path.display())),
    };
    let shaped = settings.as_object().is_some_and(|map| {
        map.get("permissions").is_none_or(|p| {
            p.as_object()
                .is_some_and(|p| p.get("allow").is_none_or(Value::is_array))
        })
    });
    if !shaped {
        return fail(format!(
            "{} has no settings object with a permissions.allow list",
            path.display()
        ));
    }
    let allow = &mut settings["permissions"]["allow"];
    if !allow.is_array() {
        *allow = json!([]);
    }
    let have: Vec<String> = allow
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|rule| rule.as_str().map(String::from))
        .collect();
    let added: Vec<&String> = wanted.iter().filter(|rule| !have.contains(rule)).collect();
    let present: Vec<&String> = wanted.iter().filter(|rule| have.contains(rule)).collect();
    if added.is_empty() {
        return json!({"ok": true, "status": "present", "added": [], "present": present, "path": short(&path), "backup": null});
    }
    let backup = if path.exists() {
        let name = format!(
            "claude-settings-{}.json",
            clock::stamp(clock::now()).replace([':', '-'], "")
        );
        let copy = state_dir.join("backups").join(name);
        if let Err(why) = fs::create_dir_all(state_dir.join("backups"))
            .and_then(|()| fs::copy(&path, &copy).map(|_| ()))
        {
            return fail(format!("the backup is not kept: {why}"));
        }
        Some(copy)
    } else {
        None
    };
    allow
        .as_array_mut()
        .into_iter()
        .for_each(|list| list.extend(added.iter().map(|rule| json!(rule))));
    let text = serde_json::to_string_pretty(&settings).unwrap_or_default();
    let written = path
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(&path, format!("{text}\n")));
    if let Err(why) = written {
        return fail(format!("{} is not written: {why}", path.display()));
    }
    json!({"ok": true, "status": "added", "added": added, "present": present, "path": short(&path), "backup": backup.map(|b| short(&b))})
}

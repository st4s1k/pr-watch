// usage.ts's reading of Claude Code's session logs (twin of usage/logs.ts): every reply records its tokens, weighed in
// units (reader/transcripts.rs units), each reply once (message id + request id). A cache of per-file replies
// (usage/usage-cache.json, by "<size>:<whole mtime secs>") keeps reruns fast; the node run keeps the same file.
use super::World;
use crate::reader::transcripts::units;
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// A reply as the week reads it: its moment (ms), its units and the log it is in
pub struct Row {
    pub at: i64,
    pub units: f64,
    pub path: String,
}

/// A reply of one log as the cache keeps it: [ISO time, units, output tokens]
type Reply = (String, f64, Value);

/// The replies of one log's text, each once
pub fn replies(text: &str) -> Vec<Reply> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for line in text.lines().filter(|l| l.contains("\"usage\"")) {
        let Ok(row) = serde_json::from_str::<Value>(line) else { continue };
        let (message, usage) = (&row["message"], &row["message"]["usage"]);
        let Some(at) = row["timestamp"].as_str().filter(|t| !t.is_empty()) else { continue };
        if !message.is_object() || !usage.is_object() || !seen.insert((message["id"].to_string(), row["requestId"].to_string())) {
            continue;
        }
        let output = usage.get("output_tokens").cloned().unwrap_or(json!(0));
        out.push((at.to_string(), units(usage, message["model"].as_str().unwrap_or("")), output));
    }
    out
}

/// Every `.jsonl` under `dir`, none hidden, folder links followed
fn logs_under(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let (path, name) = (entry.path(), entry.file_name().to_string_lossy().to_string());
        if name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            logs_under(&path, found);
        } else if name.ends_with(".jsonl") {
            found.push(path);
        }
    }
}

/// The leftovers of earlier writes to `path` that died, `<path>.<pid>.tmp` over an hour old (a younger one may be under way)
fn drop_old_tmp(path: &Path) {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else { return };
    let mine = format!("{}.", name.to_string_lossy());
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let found = entry.file_name().to_string_lossy().to_string();
        let old = entry.metadata().and_then(|m| m.modified()).is_ok_and(|t| SystemTime::now().duration_since(t).unwrap_or_default() > Duration::from_secs(3600));
        if found.starts_with(&mine) && found.ends_with(".tmp") && old {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Every reply in the logs written since `since` (ms), a log read again only when its size or mtime changed
pub fn load_all(w: &World, since: i64) -> Vec<Row> {
    let file = w.usage("usage-cache.json");
    let kept = w.json(&file).and_then(|v| v.as_object().cloned()).unwrap_or_default();
    let mut found = Vec::new();
    logs_under(&w.projects(), &mut found);
    let (mut rows, mut fresh) = (Vec::new(), Map::new());
    for path in found {
        let Ok(meta) = fs::metadata(&path) else { continue };
        let Ok(since_epoch) = meta.modified().map(|t| t.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default()) else { continue };
        if (since_epoch.as_millis() as i64) < since {
            continue;
        }
        let key = path.to_string_lossy().to_string();
        let stamp = format!("{}:{}", meta.len(), since_epoch.as_secs());
        let entry = match kept.get(&key).filter(|e| e["stamp"] == json!(stamp) && e["replies"].is_array()) {
            Some(entry) => entry.clone(),
            None => match fs::read_to_string(&path) {
                Ok(text) => json!({"stamp": stamp, "replies": replies(&text)}),
                Err(_) => continue, // gone while read: the next look has it
            },
        };
        for r in entry["replies"].as_array().into_iter().flatten() {
            let Some(at) = r[0].as_str().and_then(|t| w.moment(t)) else { continue };
            rows.push(Row { at, units: r[1].as_f64().unwrap_or(0.0), path: key.clone() });
        }
        fresh.insert(key, entry);
    }
    drop_old_tmp(&file);
    w.put(&file, &Value::Object(fresh));
    rows.retain(|r| r.at >= since);
    rows
}

/// The units of the rows that `keep` says
pub fn sum(rows: &[Row], keep: impl Fn(&Row) -> bool) -> f64 {
    rows.iter().filter(|r| keep(r)).map(|r| r.units).sum()
}

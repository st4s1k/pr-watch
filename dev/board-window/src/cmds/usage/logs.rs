use super::World;
use crate::reader::transcripts::units;
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub struct Row {
    pub at: i64,
    pub units: f64,
    pub path: String,
}

impl Row {
    pub fn sum(rows: &[Row], keep: impl Fn(&Row) -> bool) -> f64 {
        rows.iter()
            .filter(|r| keep(r))
            .map(|r| r.units)
            .sum::<f64>()
            + 0.0
    }
}

type Reply = (String, f64, Value);

pub struct Logs<'a> {
    w: &'a World,
}

impl<'a> Logs<'a> {
    pub fn new(w: &'a World) -> Self {
        Logs { w }
    }

    pub fn replies(text: &str) -> Vec<Reply> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for line in text.lines().filter(|l| l.contains("\"usage\"")) {
            let Ok(row) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            let (message, usage) = (&row["message"], &row["message"]["usage"]);
            let Some(at) = row["timestamp"].as_str().filter(|t| !t.is_empty()) else {
                continue;
            };
            if !message.is_object()
                || !usage.is_object()
                || !seen.insert((message["id"].to_string(), row["requestId"].to_string()))
            {
                continue;
            }
            let output = usage.get("output_tokens").cloned().unwrap_or(json!(0));
            out.push((
                at.to_string(),
                units(usage, message["model"].as_str().unwrap_or("")),
                output,
            ));
        }
        out
    }

    pub fn agy_replies(text: &str) -> Vec<Reply> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for line in text.lines().filter(|l| l.contains("PLANNER_RESPONSE")) {
            let Ok(row) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            if row["type"].as_str() != Some("PLANNER_RESPONSE") {
                continue;
            }
            let at = row["created_at"].as_str().unwrap_or("");
            if !row["step_index"].is_null()
                && !seen.insert((row["step_index"].to_string(), at.to_string()))
            {
                continue;
            }
            let output = row.get("output_tokens").cloned().unwrap_or(json!(0));
            out.push((
                at.to_string(),
                crate::reader::transcripts::agy_units(&row),
                output,
            ));
        }
        out
    }

    pub(crate) fn under(dir: &Path, found: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let (path, name) = (
                entry.path(),
                entry.file_name().to_string_lossy().to_string(),
            );
            if name.starts_with('.') {
                continue;
            }
            if path.is_dir() {
                Logs::under(&path, found);
            } else if path.extension().is_some_and(|e| e == "jsonl") {
                found.push(path);
            }
        }
    }

    fn drop_old_tmp(path: &Path) {
        let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
            return;
        };
        let mine = format!("{}.", name.to_string_lossy());
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let found = entry.file_name().to_string_lossy().to_string();
            let old = entry.metadata().and_then(|m| m.modified()).is_ok_and(|t| {
                SystemTime::now().duration_since(t).unwrap_or_default() > Duration::from_secs(3600)
            });
            if found.starts_with(&mine)
                && entry.path().extension().is_some_and(|e| e == "tmp")
                && old
            {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    pub fn since(&self, since: i64) -> Vec<Row> {
        let w = self.w;
        let file = w.usage("usage-cache.json");
        let kept = w
            .json(&file)
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        let mut found = Vec::new();
        Logs::under(&w.projects(), &mut found);
        let (mut rows, mut fresh) = (Vec::new(), Map::new());
        for path in found {
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            let Ok(since_epoch) = meta
                .modified()
                .map(|t| t.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default())
            else {
                continue;
            };
            if i64::try_from(since_epoch.as_millis()).unwrap_or(i64::MAX) < since {
                continue;
            }
            let key = path.to_string_lossy().to_string();
            let stamp = format!("{}:{}", meta.len(), since_epoch.as_secs());
            let entry = match kept
                .get(&key)
                .filter(|e| e["stamp"] == json!(stamp) && e["replies"].is_array())
            {
                Some(entry) => entry.clone(),
                None => match fs::read_to_string(&path) {
                    Ok(text) => json!({"stamp": stamp, "replies": Logs::replies(&text)}),
                    Err(_) => continue,
                },
            };
            for r in entry["replies"].as_array().into_iter().flatten() {
                let Some(at) = r[0].as_str().and_then(|t| w.moment(t)) else {
                    continue;
                };
                rows.push(Row {
                    at,
                    units: r[1].as_f64().unwrap_or(0.0),
                    path: key.clone(),
                });
            }
            fresh.insert(key, entry);
        }
        Logs::drop_old_tmp(&file);
        w.put(&file, &Value::Object(fresh));
        rows.retain(|r| r.at >= since);
        rows
    }

    pub fn sessions(&self, sids: &[String]) -> Vec<Row> {
        let w = self.w;
        let projects: Vec<PathBuf> = fs::read_dir(w.projects())
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| !e.file_name().to_string_lossy().starts_with('.') && e.path().is_dir())
            .map(|e| e.path())
            .collect();
        let mut rows = Vec::new();
        for sid in sids
            .iter()
            .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        {
            let mut found: Vec<PathBuf> = projects
                .iter()
                .map(|p| p.join(format!("{sid}.jsonl")))
                .filter(|p| p.symlink_metadata().is_ok())
                .collect();
            for p in &projects {
                Logs::under(&p.join(sid), &mut found);
            }
            for path in found {
                for (at, units, _) in fs::read_to_string(&path)
                    .map(|t| Logs::replies(&t))
                    .unwrap_or_default()
                {
                    if let Some(at) = w.moment(&at) {
                        rows.push(Row {
                            at,
                            units,
                            path: path.to_string_lossy().to_string(),
                        });
                    }
                }
            }
        }
        rows
    }
}

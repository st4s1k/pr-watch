use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use chrono::DateTime;
use serde_json::Value;

#[derive(Clone, Debug)]
pub struct Reply {
    pub at: i64,
    pub units: f64,
    pub model: &'static str,
}

const MODELS: [(&str, &str, f64); 4] = [
    ("opus", "Opus", 1.0),
    ("fable", "Fable", 2.0),
    ("sonnet", "Sonnet", 0.6),
    ("haiku", "Haiku", 0.2),
];

type Mark = (u64, SystemTime);
type Kept = HashMap<PathBuf, (Mark, Vec<Reply>)>;
static READ: Mutex<Option<Kept>> = Mutex::new(None);

pub fn claude_dir() -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(|| prw_core::computer::Computer::user_dir().map(|home| home.join(".claude")))
}

pub fn all_logs() -> Vec<PathBuf> {
    let Some(projects) = claude_dir().map(|dir| dir.join("projects")) else {
        return Vec::new();
    };
    let folders = fs::read_dir(projects).into_iter().flatten().flatten();
    folders
        .flat_map(|folder| fs::read_dir(folder.path()).into_iter().flatten().flatten())
        .map(|file| file.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "jsonl"))
        .collect()
}

pub fn log_in_project(folder: &Path, id: &str) -> Option<PathBuf> {
    let projects = claude_dir()?.join("projects");
    let real = fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
    [folder, real.as_path()]
        .iter()
        .map(|path| {
            let name: String = path
                .to_string_lossy()
                .chars()
                .map(|sign| {
                    if sign.is_ascii_alphanumeric() {
                        sign
                    } else {
                        '-'
                    }
                })
                .collect();
            projects.join(name).join(format!("{id}.jsonl"))
        })
        .find(|log| log.is_file())
}

pub fn log_of(id: &str) -> Option<PathBuf> {
    log_in(&all_logs(), id).cloned()
}

pub fn log_in<'a>(logs: &'a [PathBuf], id: &str) -> Option<&'a PathBuf> {
    let name = format!("{id}.jsonl");
    logs.iter()
        .find(|path| path.file_name().is_some_and(|file| *file == *name))
}

pub fn models(path: &Path) -> Vec<&'static str> {
    let mut counts: Vec<(&'static str, usize)> = Vec::new();
    for reply in replies(path).iter().filter(|reply| !reply.model.is_empty()) {
        match counts.iter_mut().find(|(word, _)| *word == reply.model) {
            Some((_, count)) => *count += 1,
            None => counts.push((reply.model, 1)),
        }
    }
    counts.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    counts.into_iter().map(|(word, _)| word).collect()
}

fn mark(path: &Path) -> Option<Mark> {
    let seen = fs::metadata(path).ok()?;
    Some((seen.len(), seen.modified().ok()?))
}

pub fn written(path: &Path) -> Option<i64> {
    let (_, modified) = mark(path)?;
    let secs = modified
        .duration_since(SystemTime::UNIX_EPOCH)
        .ok()?
        .as_secs();
    i64::try_from(secs).ok()
}

pub fn replies(path: &Path) -> Vec<Reply> {
    let Some(now) = mark(path) else {
        return Vec::new();
    };
    let mut kept = READ
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let cache = kept.get_or_insert_with(HashMap::new);
    if let Some((was, found)) = cache.get(path) {
        if *was == now {
            return found.clone();
        }
    }
    let found = read(path);
    cache.insert(path.to_path_buf(), (now, found.clone()));
    found
}

fn read(path: &Path) -> Vec<Reply> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for line in text.lines().filter(|line| line.contains("\"usage\"")) {
        let Ok(entry) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let message = &entry["message"];
        if !message["usage"].is_object()
            || !seen.insert((message["id"].to_string(), entry["requestId"].to_string()))
        {
            continue;
        }
        let model = message["model"].as_str().unwrap_or("");
        let at = entry["timestamp"]
            .as_str()
            .and_then(|text| DateTime::parse_from_rfc3339(text).ok())
            .map_or(0, |at| at.timestamp());
        let (word, factor) = MODELS
            .iter()
            .find(|(name, _, _)| model.contains(name))
            .map_or(("", 1.0), |(_, word, factor)| (*word, *factor));
        found.push(Reply {
            at,
            units: units(&message["usage"]) * factor,
            model: word,
        });
    }
    found
}

fn units(usage: &Value) -> f64 {
    let count = |key: &str| usage[key].as_f64().unwrap_or(0.0);
    let written_1h = usage["cache_creation"]["ephemeral_1h_input_tokens"]
        .as_f64()
        .unwrap_or(0.0);
    let written_5m = count("cache_creation_input_tokens") - written_1h;
    count("input_tokens")
        + 1.25 * written_5m
        + 2.0 * written_1h
        + 0.1 * count("cache_read_input_tokens")
        + 5.0 * count("output_tokens")
}

pub fn since<'a>(paths: impl IntoIterator<Item = &'a PathBuf>, since: i64) -> f64 {
    paths
        .into_iter()
        .flat_map(|path| replies(path))
        .filter(|reply| reply.at >= since)
        .map(|reply| reply.units)
        .sum()
}

#[cfg(test)]
#[path = "tests/units.rs"]
mod tests;

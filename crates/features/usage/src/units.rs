use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::SystemTime;

use chrono::DateTime;
use num_traits::ToPrimitive;
use prw_core::cli::log::SessionLog;
use prw_core::cli::Cli;
use prw_types::clock;
use serde_json::Value;

use crate::share::Span;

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

const AGY_MODELS: [(&str, &str); 10] = [
    ("gemini-pro-orchestrator", "Gemini Pro Orchestrator"),
    ("gemini-4-neon", "Gemini 4 Neon"),
    ("gemini-4-carbon", "Gemini 4 Carbon"),
    ("gemini-4-hydrogen", "Gemini 4 Hydrogen"),
    ("gemini-4-argon", "Gemini 4 Argon"),
    ("gemini-3.1-pro", "Gemini 3.1 Pro"),
    ("gemini-3-flash", "Gemini 3 Flash"),
    ("opus", "Opus (Antigravity)"),
    ("sonnet", "Sonnet (Antigravity)"),
    ("haiku", "Haiku (Antigravity)"),
];

type Mark = (u64, SystemTime);
struct Kept {
    mark: Mark,
    replies: Vec<Reply>,
}

static READ: LazyLock<Mutex<HashMap<(&'static str, PathBuf), Kept>>> =
    LazyLock::new(Mutex::default);

pub struct ConversationUse {
    cli: Cli,
    log: PathBuf,
}

impl ConversationUse {
    pub fn new(cli: Cli, log: impl Into<PathBuf>) -> Self {
        Self {
            cli,
            log: log.into(),
        }
    }

    pub fn claude(log: impl Into<PathBuf>) -> Self {
        Self::new(Cli::Claude, log)
    }

    pub fn files(&self) -> Vec<PathBuf> {
        let mut out = vec![self.log.clone()];
        if self.cli == Cli::Claude {
            let subagents = self.log.with_extension("").join("subagents");
            Self::collect_jsonl(&subagents, &mut out);
        }
        out
    }

    fn collect_jsonl(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                Self::collect_jsonl(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "jsonl") {
                out.push(path);
            }
        }
    }

    pub fn written(&self) -> Option<i64> {
        self.files().iter().filter_map(|path| written(path)).max()
    }

    pub fn units_since(&self, since: i64) -> f64 {
        self.units_in(since, None)
    }

    pub fn units_in(&self, from: i64, to: Option<i64>) -> f64 {
        self.files()
            .into_iter()
            .flat_map(|path| replies_for(self.cli, &path))
            .filter(|reply| reply.at >= from && to.is_none_or(|end| reply.at < end))
            .map(|reply| reply.units)
            .sum()
    }

    pub fn models(&self) -> Vec<&'static str> {
        self.models_in(i64::MIN, None)
    }

    pub fn models_in(&self, from: i64, to: Option<i64>) -> Vec<&'static str> {
        let mut counts: Vec<(&'static str, usize)> = Vec::new();
        for reply in self
            .files()
            .into_iter()
            .flat_map(|path| replies_for(self.cli, &path))
            .filter(|reply| {
                !reply.model.is_empty() && reply.at >= from && to.is_none_or(|end| reply.at < end)
            })
        {
            match counts.iter_mut().find(|(word, _)| *word == reply.model) {
                Some((_, count)) => *count += 1,
                None => counts.push((reply.model, 1)),
            }
        }
        counts.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        counts.into_iter().map(|(word, _)| word).collect()
    }
}

pub fn claude_dir() -> Option<PathBuf> {
    Cli::claude_dir()
}

pub fn all_logs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for folder in SessionLog::claude_folders() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                ConversationUse::collect_jsonl(&path.join("subagents"), &mut out);
            } else if path.extension().is_some_and(|ext| ext == "jsonl") {
                out.push(path);
            }
        }
    }
    out
}

pub fn log_in<'a>(logs: &'a [PathBuf], id: &str) -> Option<&'a PathBuf> {
    let name = format!("{id}.jsonl");
    logs.iter().find(|path| {
        path.file_name().is_some_and(|file| *file == *name)
            && !path
                .components()
                .any(|part| part.as_os_str() == "subagents")
    })
}

pub fn models(path: &Path) -> Vec<&'static str> {
    models_for(Cli::Claude, path)
}

pub fn models_for(cli: Cli, path: &Path) -> Vec<&'static str> {
    ConversationUse::new(cli, path).models()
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

fn is_recent(modified: SystemTime, now: i64) -> bool {
    let cutoff = now - Span::Week.length();
    modified
        .duration_since(SystemTime::UNIX_EPOCH)
        .ok()
        .and_then(|dur| i64::try_from(dur.as_secs()).ok())
        .is_some_and(|at| at >= cutoff)
}

fn prune_read(cache: &mut HashMap<(&'static str, PathBuf), Kept>, now: i64) {
    cache.retain(|(_, path), kept| is_recent(kept.mark.1, now) && path.exists());
}

pub fn replies(path: &Path) -> Vec<Reply> {
    replies_for(Cli::Claude, path)
}

pub fn replies_for(cli: Cli, path: &Path) -> Vec<Reply> {
    replies_for_with(cli, path, |file| match cli {
        Cli::Claude => read(file),
        Cli::Agy => read_agy(file),
    })
}

fn replies_for_with(cli: Cli, path: &Path, parse: impl FnOnce(&Path) -> Vec<Reply>) -> Vec<Reply> {
    let key = (cli.word(), path.to_path_buf());
    let Some(now) = mark(path) else {
        let mut cache = READ
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        cache.remove(&key);
        return Vec::new();
    };
    let check_now = clock::now();
    let fresh = is_recent(now.1, check_now);
    {
        let mut cache = READ
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        prune_read(&mut cache, check_now);
        if let Some(kept) = cache.get(&key) {
            if kept.mark == now {
                return kept.replies.clone();
            }
        }
    }
    let found = parse(path);
    if fresh {
        let mut cache = READ
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        cache.insert(
            key,
            Kept {
                mark: now,
                replies: found.clone(),
            },
        );
    }
    found
}

fn agy_model_word(model: &str) -> &'static str {
    let lower = model.to_lowercase();
    AGY_MODELS
        .iter()
        .find(|(prefix, _)| lower.contains(prefix))
        .map_or("", |(_, word)| *word)
}

fn read_agy(path: &Path) -> Vec<Reply> {
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for entry in SessionLog::at(Cli::Agy, path).entries() {
        let Some(tokens) = entry.tokens else {
            continue;
        };
        if !seen.insert(tokens.message_key) {
            continue;
        }
        let input = tokens.input.to_f64().unwrap_or(0.0);
        let cache_read = tokens.cache_read.to_f64().unwrap_or(0.0);
        let output = tokens.output.to_f64().unwrap_or(0.0);
        found.push(Reply {
            at: entry.at.unwrap_or(0),
            units: input + 0.1 * cache_read + 5.0 * output,
            model: agy_model_word(&tokens.model),
        });
    }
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
    let written_5m = (count("cache_creation_input_tokens") - written_1h).max(0.0);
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

pub fn since_for(cli: Cli, path: &Path, since: i64) -> f64 {
    replies_for(cli, path)
        .into_iter()
        .filter(|reply| reply.at >= since)
        .map(|reply| reply.units)
        .sum()
}

#[cfg(test)]
#[path = "tests/units.rs"]
mod tests;

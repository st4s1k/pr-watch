use crate::Error;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub const AGY_WEIGHT: f64 = 1.0;

const CHUNK: u64 = 4 * 1024 * 1024;
const KEYS: usize = 200;
const ENDED: usize = 20;
const MODEL: [(&str, f64); 4] = [
    ("opus", 1.0),
    ("fable", 2.0),
    ("sonnet", 0.6),
    ("haiku", 0.2),
];

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub at: u64,
    pub units: f64,
    pub keys: Vec<String>,
    #[serde(default)]
    pub week: f64,
}

#[derive(Default)]
pub struct Places {
    file: Option<PathBuf>,
    by: BTreeMap<String, Place>,
    used: HashSet<String>,
    saved: String,
}

impl Places {
    pub fn open(file: &Path) -> Places {
        let by: BTreeMap<String, Place> = fs::read_to_string(file)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let saved = serde_json::to_string(&by).unwrap_or_default();
        Places {
            file: Some(file.to_path_buf()),
            by,
            used: HashSet::new(),
            saved,
        }
    }

    pub fn at(&mut self, file: &Path) {
        if self.file.is_none() {
            *self = Places::open(file);
        }
    }

    pub fn get(&mut self, log: &Path) -> Place {
        self.by.get(&key(log)).cloned().unwrap_or_default()
    }

    fn put(&mut self, log: &Path, place: Place) {
        self.used.insert(key(log));
        self.by.insert(key(log), place);
    }

    pub fn save(&mut self) {
        let Some(file) = self.file.clone() else {
            return;
        };
        let mut ended: Vec<(std::time::SystemTime, String)> = self
            .by
            .keys()
            .filter(|k| !self.used.contains(*k))
            .filter_map(|k| Some((fs::metadata(k).ok()?.modified().ok()?, k.clone())))
            .collect();
        ended.sort();
        let keep: HashSet<String> = ended
            .into_iter()
            .rev()
            .take(ENDED)
            .map(|(_, k)| k)
            .chain(self.used.drain())
            .collect();
        self.by.retain(|k, _| keep.contains(k));
        let text = serde_json::to_string(&self.by).unwrap_or_default();
        if text == self.saved {
            return;
        }
        if super::kept::save(&file, &text) {
            self.saved = text;
        }
    }
}

fn key(log: &Path) -> String {
    log.to_string_lossy().into_owned()
}

pub fn units(usage: &Value, model: &str) -> f64 {
    let n = |v: &Value| v.as_f64().unwrap_or(0.0);
    let written_1h = n(&usage["cache_creation"]["ephemeral_1h_input_tokens"]);
    let written_5m = n(&usage["cache_creation_input_tokens"]) - written_1h;
    let raw = n(&usage["input_tokens"])
        + 1.25 * written_5m
        + 2.0 * written_1h
        + 0.1 * n(&usage["cache_read_input_tokens"])
        + 5.0 * n(&usage["output_tokens"]);
    raw * MODEL
        .iter()
        .find(|(name, _)| model.contains(name))
        .map_or(1.0, |(_, weight)| *weight)
}

pub fn agy_units(row: &Value) -> f64 {
    let n = |k: &str| row[k].as_f64().unwrap_or(0.0);
    (n("input_tokens") + n("cache_read_tokens") + n("output_tokens")) * AGY_WEIGHT
}

pub fn agy_log_of(brain: &Path, sid: &str) -> Option<PathBuf> {
    if sid.is_empty() {
        return None;
    }
    let path = brain
        .join(sid)
        .join(".system_generated/logs/transcript_full.jsonl");
    path.is_file().then_some(path)
}

fn shown(v: &Value) -> String {
    match v {
        Value::Null => "undefined".into(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

pub fn add_lines(text: &str, place: &mut Place, since: Option<Timestamp>) {
    let mut seen: HashSet<String> = place.keys.iter().cloned().collect();
    for line in text.lines().filter(|l| l.contains("\"usage\"")) {
        let Ok(row) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let usage = &row["message"]["usage"];
        if !usage.is_object() || row["timestamp"].as_str().is_none_or(str::is_empty) {
            continue;
        }
        let key = format!(
            "{} {}",
            shown(&row["message"]["id"]),
            shown(&row["requestId"])
        );
        if !seen.insert(key.clone()) {
            continue;
        }
        place.keys.push(key);
        let used = units(usage, row["message"]["model"].as_str().unwrap_or(""));
        place.units += used;
        let at = row["timestamp"]
            .as_str()
            .and_then(|t| t.parse::<Timestamp>().ok());
        if since.is_some_and(|from| at.is_some_and(|at| at >= from)) {
            place.week += used;
        }
    }
    let extra = place.keys.len().saturating_sub(KEYS);
    place.keys.drain(..extra);
}

pub fn add_agy_lines(text: &str, place: &mut Place, since: Option<Timestamp>) {
    let mut seen: HashSet<String> = place.keys.iter().cloned().collect();
    for line in text.lines().filter(|l| l.contains("PLANNER_RESPONSE")) {
        let Ok(row) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if row["type"].as_str() != Some("PLANNER_RESPONSE") {
            continue;
        }
        if !row["step_index"].is_null() {
            let key = format!(
                "{} {}",
                shown(&row["step_index"]),
                shown(&row["created_at"])
            );
            if !seen.insert(key.clone()) {
                continue;
            }
            place.keys.push(key);
        }
        let used = agy_units(&row);
        place.units += used;
        let at = row["created_at"]
            .as_str()
            .and_then(|t| t.parse::<Timestamp>().ok());
        if since.is_some_and(|from| at.is_some_and(|at| at >= from)) {
            place.week += used;
        }
    }
    let extra = place.keys.len().saturating_sub(KEYS);
    place.keys.drain(..extra);
}

fn read_chunk(
    path: &Path,
    place: &mut Place,
    since: Option<Timestamp>,
    add: fn(&str, &mut Place, Option<Timestamp>),
) -> bool {
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let size = file.metadata().map_or(0, |m| m.len());
    if size < place.at {
        *place = Place::default();
    }
    if place.at >= size {
        return false;
    }
    let mut chunk = Vec::new();
    if file.seek(SeekFrom::Start(place.at)).is_err()
        || (&mut file).take(CHUNK).read_to_end(&mut chunk).is_err()
    {
        return false;
    }
    match chunk.iter().rposition(|b| *b == b'\n') {
        Some(end) => {
            add(&String::from_utf8_lossy(&chunk[..=end]), place, since);
            place.at += end as u64 + 1;
            true
        }
        None if chunk.len() as u64 == CHUNK => {
            place.at += CHUNK;
            true
        }
        None => false,
    }
}

pub fn chunk_on(path: &Path, place: &mut Place, since: Option<Timestamp>) -> bool {
    read_chunk(path, place, since, add_lines)
}

pub fn read_on(path: &Path, place: &mut Place) {
    while chunk_on(path, place, None) {}
}

pub fn read_agy_on(path: &Path, place: &mut Place) {
    while read_chunk(path, place, None, add_agy_lines) {}
}

pub fn record_of(claude: &Path, pid: &str) -> Result<(String, String), Error> {
    let file = claude.join("sessions").join(format!("{pid}.json"));
    let text = fs::read_to_string(&file)
        .map_err(|_| Error::Unread(format!("no record of session {pid} ({})", file.display())))?;
    let json: Value = serde_json::from_str(&text)
        .map_err(|e| Error::Unread(format!("{} is not JSON: {e}", file.display())))?;
    match json["sessionId"].as_str().filter(|s| !s.is_empty()) {
        Some(sid) => Ok((
            sid.to_string(),
            json["cwd"].as_str().unwrap_or("").to_string(),
        )),
        None => Err(Error::Unread(format!(
            "{} names no session",
            file.display()
        ))),
    }
}

pub fn project_folder(cwd: &str) -> String {
    cwd.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

pub fn logs_of(claude: &Path, sid: &str, cwd: &str) -> Vec<PathBuf> {
    let projects = claude.join("projects");
    let name = format!("{sid}.jsonl");
    let direct = projects.join(project_folder(cwd)).join(&name);
    let main = if !cwd.is_empty() && direct.is_file() {
        Some(direct)
    } else {
        let mut folders: Vec<PathBuf> = fs::read_dir(&projects)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .collect();
        folders.sort();
        folders
            .into_iter()
            .map(|f| f.join(&name))
            .find(|p| p.is_file())
    };
    main.map_or(vec![], |main| with_agents(&main))
}

pub fn with_agents(main: &Path) -> Vec<PathBuf> {
    let mut agents = Vec::new();
    agents_in(&main.with_extension(""), &mut agents);
    agents.sort();
    std::iter::once(main.to_path_buf()).chain(agents).collect()
}

fn agents_in(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            agents_in(&path, found);
        } else if path.extension().is_some_and(|e| e == "jsonl") {
            found.push(path);
        }
    }
}

const TAIL: u64 = 400_000;

pub fn note_of(claude: &Path, pid: &str) -> Option<String> {
    let (sid, cwd) = record_of(claude, pid).ok()?;
    let path = logs_of(claude, &sid, &cwd).into_iter().next()?;
    let mut file = File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(size.saturating_sub(TAIL))).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    for line in String::from_utf8_lossy(&bytes).lines().rev() {
        let Ok(row) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if row["type"] != "assistant" {
            continue;
        }
        let blocks = row["message"]["content"].as_array().into_iter().flatten();
        let texts: Vec<&str> = blocks
            .filter(|b| b["type"] == "text")
            .filter_map(|b| b["text"].as_str())
            .filter(|t| !t.trim().is_empty())
            .collect();
        if let Some(last) = texts.last() {
            return Some(last.split_whitespace().collect::<Vec<_>>().join(" "));
        }
    }
    Some(String::new())
}

pub fn cost(claude: &Path, pid: &str, places: &mut Places) -> Result<f64, Error> {
    cost_so_far(claude, pid, places)?
        .ok_or_else(|| Error::Unread(format!("session {pid} has no record or log yet")))
}

pub fn cost_so_far(claude: &Path, pid: &str, places: &mut Places) -> Result<Option<f64>, Error> {
    if !claude
        .join("sessions")
        .join(format!("{pid}.json"))
        .is_file()
    {
        return Ok(None);
    }
    let (sid, cwd) = record_of(claude, pid)?;
    let logs = logs_of(claude, &sid, &cwd);
    if logs.is_empty() {
        return Ok(None);
    }
    let mut total = 0.0;
    for log in logs {
        let mut place = places.get(&log);
        read_on(&log, &mut place);
        total += place.units;
        places.put(&log, place);
    }
    Ok(Some((total / 1e6 * 100.0).round() / 100.0))
}

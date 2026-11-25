// What a Claude session cost so far, in M units, from its own logs (the read in Rust, part 4; it was devboard/hooks/reader/
// cost.ts and transcript.ts). Claude Code's record of a live session (<claude>/sessions/
// <pid>.json) names its session id and folder; its replies are in <claude>/projects/<folder>/<id>.jsonl and its agents'
// in <id>/**/*.jsonl. Each reply counts once, weighed: input 1, cache write 1.25 (5 min) or 2 (1 h), cache read 0.1,
// output 5; Fable 2.0; Sonnet is 0.6 of Opus and Haiku 0.2. A log is read on from where the last read stopped, a part at a time,
// and the places are kept in state/.progress-board-costs.json so a restart does not read every log again.
use crate::Error;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// A log is read this much at a time
const CHUNK: u64 = 4 * 1024 * 1024;
/// Reply keys kept per log: a reply's lines come together
const KEYS: usize = 200;
/// The logs of ended sessions kept in the file
const ENDED: usize = 20;
/// Each model's weight against Opus (list price: Fable 5.2 $8/$40 per M, Opus 5.5 $4/$20)
const MODEL: [(&str, f64); 4] = [
    ("opus", 1.0),
    ("fable", 2.0),
    ("sonnet", 0.6),
    ("haiku", 0.2),
];

/// Where the last read of a log stopped: the byte, the units so far, the last replies' keys, and the units of the replies
/// from a moment on (the runners' shares of the week, shares.rs)
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub at: u64,
    pub units: f64,
    pub keys: Vec<String>,
    #[serde(default)]
    pub week: f64,
}

/// The places of the logs, by path: loaded from the file once, saved back only when they changed
#[derive(Default)]
pub struct Places {
    file: Option<PathBuf>,
    by: BTreeMap<String, Place>,
    used: HashSet<String>,
    saved: String,
}

impl Places {
    /// The places kept in `file` (none yet when it is missing or odd); `save` writes them back there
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

    /// Opens `file` the first time; the later calls leave the places as they are
    pub fn at(&mut self, file: &Path) {
        if self.file.is_none() {
            *self = Places::open(file);
        }
    }

    /// The place of a log, the start of it when none is kept
    pub fn get(&mut self, log: &Path) -> Place {
        self.by.get(&key(log)).cloned().unwrap_or_default()
    }

    fn put(&mut self, log: &Path, place: Place) {
        self.used.insert(key(log));
        self.by.insert(key(log), place);
    }

    /// Writes the places back when they changed: those read now, and the newest 20 of the logs that are not read now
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

/// One reply's units: `usage` is the reply's token counts, `model` the model that made it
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

/// A value as JavaScript's String() prints it for a reply's key: the text itself, "undefined" for none
fn shown(v: &Value) -> String {
    match v {
        Value::Null => "undefined".into(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// The units of these log lines added to `place`, each reply once (by its message id and request id); with `since`, those of
/// the replies from then on are summed apart too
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

/// A log read on one chunk from its place: the whole lines past it. A file smaller than the place is a new one under the
/// name: it starts over. False when nothing more could be taken: the end, or a line still being written
pub fn chunk_on(path: &Path, place: &mut Place, since: Option<Timestamp>) -> bool {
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
            add_lines(&String::from_utf8_lossy(&chunk[..=end]), place, since);
            place.at += end as u64 + 1;
            true
        }
        None if chunk.len() as u64 == CHUNK => {
            place.at += CHUNK; // one line past a chunk: no reply, gone past
            true
        }
        None => false,
    }
}

/// A log read on from its place to its end, a chunk at a time
pub fn read_on(path: &Path, place: &mut Place) {
    while chunk_on(path, place, None) {}
}

/// The session id and folder of the Claude session `pid`, or why there are none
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

/// Claude Code's folder for a working folder: each character not a letter or a digit is a dash
pub fn project_folder(cwd: &str) -> String {
    cwd.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// The transcript of session `sid` (in its folder's project, else the first project that has it) and the logs of its
/// agents beside it; none when the transcript is not there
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

/// A transcript and the logs of its agents beside it
pub fn with_agents(main: &Path) -> Vec<PathBuf> {
    let mut agents = Vec::new();
    agents_in(&main.with_extension(""), &mut agents);
    agents.sort();
    std::iter::once(main.to_path_buf()).chain(agents).collect()
}

/// Every .jsonl under `folder`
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

/// How much of the end of a transcript the last words are looked for in
const TAIL: u64 = 400_000;

/// The last words of the Claude session `pid`: its latest text, in single spaces, from the end of its own transcript. None
/// when it has no record or no transcript; "" when no reply at the end has a text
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

/// What the Claude session `pid` cost so far in M units (two decimals), or why it cannot be said
pub fn cost(claude: &Path, pid: &str, places: &mut Places) -> Result<f64, Error> {
    cost_so_far(claude, pid, places)?
        .ok_or_else(|| Error::Unread(format!("session {pid} has no record or log yet")))
}

/// The same, with none while the session has no record or no log: it has not replied yet, which is no error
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

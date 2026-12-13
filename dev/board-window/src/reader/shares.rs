use super::kept::save;
use super::procs::Proc;
use super::sources::Pool;
use super::transcripts::{agy_log_of, agy_model_replies, chunk_on, logs_of, with_agents, Place};
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::Error;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const PARTS: usize = 6;
const BEFORE: i64 = 12 * 3600;
const ENDED: i64 = 12 * 3600;
const SAME_START: i64 = 3600;
const RUNNERS: [&str; 5] = ["runner", "bugs", "testfix", "tools", "refactor"];
const OWN: [&str; 5] = ["plan", "build", "review", "fix", "rebase"];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct ByRunner {
    pub runner: f64,
    pub bugs: f64,
    pub testfix: f64,
    pub tools: f64,
    pub refactor: f64,
    pub others: f64,
    #[serde(default)]
    pub jobs: BTreeMap<String, f64>,
}

impl ByRunner {
    pub fn total(&self) -> f64 {
        self.runner
            + self.bugs
            + self.testfix
            + self.tools
            + self.refactor
            + self.others
            + self.jobs.values().sum::<f64>()
    }

    pub fn part(&self, lane: &str) -> f64 {
        let total = self.total();
        if total > 0.0 {
            100.0 * self.of(lane) / total
        } else {
            0.0
        }
    }

    pub fn of(&self, lane: &str) -> f64 {
        if let Some(v) = self.jobs.get(lane) {
            return *v;
        }
        match lane {
            "queue" | "runner" => self.runner,
            "bugs" => self.bugs,
            "testfix" => self.testfix,
            "tools" => self.tools,
            "refactor" => self.refactor,
            _ => self.others,
        }
    }
}

pub type Shares = Result<Option<ByRunner>, String>;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
struct Session {
    lane: String,
    label: String,
    week: f64,
    seen: bool,
    done: bool,
    #[serde(default)]
    main: String,
    places: BTreeMap<String, Place>,
}

#[derive(Serialize, Deserialize, Debug, Default)]
struct Store {
    start: i64,
    names: BTreeMap<String, Vec<String>>,
    sids: BTreeMap<String, Session>,
}

fn label_of(name: &str) -> String {
    let stem = name.strip_suffix(".txt").unwrap_or(name);
    let label = stem.rsplit_once('-').map_or("", |(_, l)| l);
    if !label.is_empty() && label.bytes().all(|b| b.is_ascii_lowercase()) {
        label.to_string()
    } else {
        String::new()
    }
}

fn lane_of(name: &str, how: &str) -> String {
    let lane = how.lines().nth(1).unwrap_or("").trim();
    if OWN.contains(&label_of(name).as_str()) && RUNNERS.contains(&lane) {
        lane.to_string()
    } else {
        "others".to_string()
    }
}

fn store_of(kept: &mut Kept, file: &Path, start: i64) -> Store {
    match kept
        .read(file)
        .and_then(|t| serde_json::from_str::<Store>(&t).ok())
    {
        Some(was) if (was.start - start).abs() < SAME_START => was,
        _ => Store {
            start,
            ..Store::default()
        },
    }
}

fn names_of(answers: &Path, start: i64, tz: &TimeZone) -> Vec<String> {
    let from = Timestamp::from_second(start - BEFORE).map_or(String::new(), |t| {
        t.to_zoned(tz.clone()).strftime("%Y%m%d-%H%M%S").to_string()
    });
    let mut names: Vec<String> = fs::read_dir(answers)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.retain(|n| n.ends_with(".txt.sid") && !n.starts_with('.'));
    let mut names: Vec<String> = names
        .iter()
        .map(|n| n[..n.len() - ".sid".len()].to_string())
        .filter(|n| *n >= from)
        .collect();
    names.sort_by(|a, b| b.cmp(a));
    names
}

fn add_names(kept: &mut Kept, answers: &Path, store: &mut Store, names: &[String]) {
    store.names.retain(|n, _| names.contains(n));
    for name in names {
        if store.names.contains_key(name) {
            continue;
        }
        let ids = kept
            .read(&answers.join(format!("{name}.sid")))
            .unwrap_or_default();
        let mut sids: Vec<String> = vec![];
        for sid in ids.lines().map(str::trim).filter(|s| !s.is_empty()) {
            if !sids.iter().any(|s| s == sid) {
                sids.push(sid.to_string());
            }
        }
        if sids.is_empty() {
            continue;
        }
        for sid in &sids {
            match store.sids.get_mut(sid) {
                Some(s) if s.done => {
                    *s = Session {
                        done: false,
                        seen: false,
                        places: BTreeMap::new(),
                        ..s.clone()
                    }
                }
                Some(_) => {}
                None => {
                    let how = kept
                        .read(&answers.join(format!("{name}.how")))
                        .unwrap_or_default();
                    store.sids.insert(
                        sid.clone(),
                        Session {
                            lane: lane_of(name, &how),
                            label: label_of(name),
                            ..Session::default()
                        },
                    );
                }
            }
        }
        store.names.insert(name.clone(), sids);
    }
    let named: HashSet<&String> = store.names.values().flatten().collect();
    store.sids.retain(|sid, _| named.contains(sid));
}

fn read_session(
    claude: &Path,
    sid: &str,
    s: &mut Session,
    since: Timestamp,
    left: &mut usize,
) -> bool {
    let kept = Some(PathBuf::from(&s.main)).filter(|m| !s.main.is_empty() && m.is_file());
    if kept.is_none() {
        if *left == 0 {
            return false;
        }
        *left -= 1;
    }
    let logs = kept.map_or_else(|| logs_of(claude, sid, ""), |main| with_agents(&main));
    let Some(main) = logs.first() else {
        return true;
    };
    s.main = main.to_string_lossy().into_owned();
    let mut caught = true;
    for path in logs {
        let key = path.to_string_lossy().into_owned();
        let mut place = s.places.remove(&key).unwrap_or_default();
        while fs::metadata(&path).map_or(0, |m| m.len()) != place.at {
            if *left == 0 {
                caught = false;
                break;
            }
            *left -= 1;
            if !chunk_on(&path, &mut place, Some(since)) {
                break;
            }
        }
        s.places.insert(key, place);
    }
    s.week = s.places.values().map(|p| p.week).sum();
    caught
}

fn result_of(answer: &str) -> &str {
    answer
        .lines()
        .rfind(|l| {
            ["READY ", "WAITING ", "FAILED ", "PARKED "]
                .iter()
                .any(|p| l.starts_with(p))
        })
        .unwrap_or("")
}

fn ended(kept: &mut Kept, answers: &Path, names: &[&String], alive: &HashSet<&str>) -> bool {
    for n in names {
        let pid = kept
            .read(&answers.join(format!("{n}.pid")))
            .unwrap_or_default();
        if alive.contains(pid.trim()) {
            return false;
        }
    }
    let Some(newest) = names.first() else {
        return true;
    };
    if !result_of(&kept.read(&answers.join(newest)).unwrap_or_default()).is_empty() {
        return true;
    }
    let file = answers.join(newest);
    let at = fs::metadata(&file)
        .or_else(|_| fs::metadata(answers.join(format!("{newest}.sid"))))
        .ok()
        .and_then(|m| m.modified().ok());
    at.is_none_or(|at| {
        at.elapsed()
            .is_ok_and(|age| age.as_secs().cast_signed() > ENDED)
    })
}

pub fn read(
    kept: &mut Kept,
    tools: &Path,
    claude: &Path,
    alive: &[Proc],
    week: Option<i64>,
    tz: &TimeZone,
) -> Result<Option<ByRunner>, Error> {
    let Some(start) = week else {
        return Err(Error::Unread(
            "the week's start is not known: no usage calibration".into(),
        ));
    };
    let file = DevHome::of(tools).join("state/.board-shares.json");
    let answers = DevHome::of(tools).join("sessions");
    let mut store = store_of(kept, &file, start);
    let before = kept.read(&file);
    let names = names_of(&answers, store.start, tz);
    add_names(kept, &answers, &mut store, &names);
    let running: HashSet<&str> = alive.iter().map(|p| p.pid.as_str()).collect();
    let since = Timestamp::from_second(store.start)?;
    let mut parts = PARTS;
    let mut order: Vec<String> = vec![];
    for name in &names {
        order.extend(
            store
                .names
                .get(name)
                .into_iter()
                .flatten()
                .filter(|s| !order.contains(s))
                .cloned()
                .collect::<Vec<_>>(),
        );
    }
    for sid in order {
        let Some(mut s) = store.sids.remove(&sid) else {
            continue;
        };
        if !s.done {
            let mut spare = if s.seen { usize::MAX } else { parts };
            let caught = read_session(claude, &sid, &mut s, since, &mut spare);
            if !s.seen {
                parts = spare;
            }
            if caught {
                s.seen = true;
                let mine: Vec<&String> = names
                    .iter()
                    .filter(|n| store.names.get(*n).is_some_and(|ids| ids.contains(&sid)))
                    .collect();
                if ended(kept, &answers, &mine, &running) {
                    s.done = true;
                    s.places.clear();
                }
            }
        }
        store.sids.insert(sid, s);
    }
    let text = serde_json::to_string(&store).unwrap_or_default();
    if before.as_deref() != Some(text.as_str()) {
        save(&file, &text);
    }
    if !store.sids.values().all(|s| s.seen) {
        return Ok(None);
    }
    let lane = |l: &str| {
        (store
            .sids
            .values()
            .filter(|s| s.lane == l)
            .map(|s| s.week)
            .sum::<f64>()
            + 0.0)
            / 1e6
    };
    let job_keys = super::settings::JOBS.map(|(k, _, _)| k);
    let jobs: BTreeMap<String, f64> = job_keys
        .into_iter()
        .map(|k| {
            let sum = (store
                .sids
                .values()
                .filter(|s| s.lane == "others" && s.label == k)
                .map(|s| s.week)
                .sum::<f64>()
                + 0.0)
                / 1e6;
            (k.to_string(), sum)
        })
        .collect();
    let others = (store
        .sids
        .values()
        .filter(|s| s.lane == "others" && !job_keys.contains(&s.label.as_str()))
        .map(|s| s.week)
        .sum::<f64>()
        + 0.0)
        / 1e6;
    Ok(Some(ByRunner {
        runner: lane("runner"),
        bugs: lane("bugs"),
        testfix: lane("testfix"),
        tools: lane("tools"),
        refactor: lane("refactor"),
        others,
        jobs,
    }))
}

#[derive(Deserialize, Default)]
struct CachedReplyLog {
    stamp: String,
    replies: Vec<(i64, f64, Pool)>,
}

pub fn read_agy(
    kept: &mut Kept,
    tools: &Path,
    brain: &Path,
    pool: Pool,
    start: i64,
    end: i64,
    tz: &TimeZone,
) -> Result<Option<ByRunner>, Error> {
    let answers = DevHome::of(tools).join("sessions");
    let names = names_of(&answers, start, tz);
    let mut owners: HashMap<String, (String, String)> = HashMap::new();
    for name in &names {
        let ids = kept
            .read(&answers.join(format!("{name}.sid")))
            .unwrap_or_default();
        let how = kept
            .read(&answers.join(format!("{name}.how")))
            .unwrap_or_default();
        let owner = (lane_of(name, &how), label_of(name));
        for sid in ids.lines().map(str::trim).filter(|s| !s.is_empty()) {
            owners
                .entry(sid.to_string())
                .or_insert_with(|| owner.clone());
        }
    }
    let cache_file = DevHome::of(tools).join("usage/agy-usage-cache.json");
    let cache: BTreeMap<String, CachedReplyLog> = kept
        .read(&cache_file)
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let job_keys = super::settings::JOBS.map(|(k, _, _)| k);
    let mut by = ByRunner::default();
    if let Ok(entries) = fs::read_dir(brain) {
        for entry in entries.flatten() {
            let sid = entry.file_name().to_string_lossy().to_string();
            let Some(log) = agy_log_of(brain, &sid) else {
                continue;
            };
            let Ok(meta) = fs::metadata(&log) else {
                continue;
            };
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .and_then(|d| i64::try_from(d.as_secs()).ok())
                .unwrap_or(0);
            if mtime < start {
                continue;
            }
            let stamp = format!("{}:{mtime}", meta.len());
            let replies = if let Some(hit) = cache.get(&sid).filter(|c| c.stamp == stamp) {
                hit.replies.clone()
            } else if let Ok(text) = fs::read_to_string(&log) {
                agy_model_replies(&text)
            } else {
                continue;
            };
            let sum: f64 = replies
                .into_iter()
                .filter(|(at, _, reply_pool)| *reply_pool == pool && *at >= start && *at <= end)
                .map(|(_, units, _)| units / 1e6)
                .sum();
            if sum <= 0.0 {
                continue;
            }
            match owners.get(&sid) {
                Some((lane, _)) if lane == "runner" => by.runner += sum,
                Some((lane, _)) if lane == "bugs" => by.bugs += sum,
                Some((lane, _)) if lane == "testfix" => by.testfix += sum,
                Some((lane, _)) if lane == "tools" => by.tools += sum,
                Some((lane, _)) if lane == "refactor" => by.refactor += sum,
                Some((_, label)) if job_keys.contains(&label.as_str()) => {
                    *by.jobs.entry(label.clone()).or_insert(0.0) += sum;
                }
                _ => by.others += sum,
            }
        }
    }
    if by.total() > 0.0 {
        Ok(Some(by))
    } else {
        Ok(None)
    }
}

#[cfg(test)]
#[path = "tests/shares.rs"]
mod tests;

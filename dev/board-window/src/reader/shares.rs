// What each runner used of the week so far, by its own sessions (the maintainer, 2026-10-10: "I want token consumption
// percentages on all 3 runners"; the read in Rust, part 12; it was devboard/hooks/reader/shares.ts and sessionlane.ts).
// Each runner session of the week (sessions/<time>-<label>.txt, its id in .sid), its
// transcript and its agents' logs (transcripts.rs), the replies from the week's start on, summed by runner and "others", in M
// units: `prw-dev run buildcost`'s way, never queue.log's "M units since" (that counts every session on the Mac at once). A session
// is kept by its id (one that goes on in the same session counts once) in state/.board-shares.json, its logs' places while it
// runs: a read reads on only what grew, and a session that ended keeps only its sum and is not read again, so a read costs no
// more as the week grows. A session read for the first time takes a few log chunks a read (PARTS); there is no share until
// every session was read to its end once. A new week starts the file again; a reset that moved by seconds does not. Which
// sessions are the runners' is one rule with usage/builds.ts (the builds' own use, for the gate's budget): an id in
// sessions/*.txt.sid named from 12 h before the week on, its agents' logs beside its transcript; a change to it changes both.
use super::kept::save;
use super::procs::Proc;
use super::transcripts::{chunk_on, logs_of, with_agents, Place};
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::Error;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

/// First reads in one read: log chunks (up to 4 MiB each) or transcripts looked for
const PARTS: usize = 6;
/// A session started up to 12 h before the week may reply in it
const BEFORE: i64 = 12 * 3600;
/// No result 12 h on and nothing running: cut short or gone
const ENDED: i64 = 12 * 3600;
/// The same week's start, give or take its seconds (usage.ts sameReset)
const SAME_START: i64 = 3600;
/// The runners' session names, as the second line of an answer's .how gives them
const RUNNERS: [&str; 5] = ["runner", "bugs", "testfix", "tools", "refactor"];
/// The labels of a runner's own sessions
const OWN: [&str; 5] = ["plan", "build", "review", "fix", "rebase"];

/// What each runner's and job's sessions used of the week so far, M units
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
    /// A runner's or job's share by its name (runner or queue for the features runner, bugs, testfix, tools, refactor, or a job key);
    /// the rest is others
    /// Everything the week used that was counted: the runners, the jobs and the rest
    pub fn total(&self) -> f64 {
        self.runner
            + self.bugs
            + self.testfix
            + self.tools
            + self.refactor
            + self.others
            + self.jobs.values().sum::<f64>()
    }

    /// A lane's part of the counted use, in percent: all the parts and the rest add to 100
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

/// The shares: none yet while a session of the week has not been read once; why when they cannot be said
pub type Shares = Result<Option<ByRunner>, String>;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
struct Session {
    lane: String,
    label: String,
    week: f64,
    seen: bool, // read to its end once
    done: bool, // ended and read to its end: not read again
    /// Its transcript, once found: the project folders are not searched again while it is there
    #[serde(default)]
    main: String,
    places: BTreeMap<String, Place>,
}

#[derive(Serialize, Deserialize, Debug, Default)]
struct Store {
    start: i64, // the week's start, seconds since 1970
    names: BTreeMap<String, Vec<String>>,
    sids: BTreeMap<String, Session>,
}

/// An answer file's label, from its name: sessions/<time>-<label>.txt
fn label_of(name: &str) -> String {
    let stem = name.strip_suffix(".txt").unwrap_or(name);
    let label = stem.rsplit_once('-').map_or("", |(_, l)| l);
    if !label.is_empty() && label.bytes().all(|b| b.is_ascii_lowercase()) {
        label.to_string()
    } else {
        String::new()
    }
}

/// Which runner a session belongs to: a plan, build, fix or rebase session is its runner's (the second line of its .how, as
/// runner/ts/session.ts writes it); every other (the watchdog's doctors, the errors triage, the groom) and one with no record
/// is "others"
fn lane_of(name: &str, how: &str) -> String {
    let lane = how.lines().nth(1).unwrap_or("").trim();
    if OWN.contains(&label_of(name).as_str()) && RUNNERS.contains(&lane) {
        lane.to_string()
    } else {
        "others".to_string()
    }
}

/// The store as kept for this week's start (give or take its seconds); a new one for a new week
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

/// The answer files of the week (named from 12 h before it on), newest first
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

/// Each new answer file's sessions, with the runner they belong to; a session that ended and goes on is read again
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
            continue; // not written yet: the next read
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
                } // from its start: it kept no places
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

/// Reads on each log of session `sid` while chunks are left; whether nothing is left to read now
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
            return false; // looking for its transcript takes a part
        }
        *left -= 1;
    }
    let logs = kept.map_or_else(|| logs_of(claude, sid, ""), |main| with_agents(&main));
    let Some(main) = logs.first() else {
        return true; // no transcript (yet): nothing to read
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
                break; // a line still being written: the next read takes it
            }
        }
        s.places.insert(key, place);
    }
    s.week = s.places.values().map(|p| p.week).sum();
    caught
}

/// A session's result line: the last READY, WAITING, FAILED or PARKED of its answer ("" for none)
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

/// Whether a session ended: none of its answers runs (a .pid whose process is alive) and the newest says its result or is 12 h
/// old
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
    at.is_none_or(|at| at.elapsed().is_ok_and(|age| age.as_secs() as i64 > ENDED))
}

/// Each runner's units of the week in M units, none until every session was read once. `week` is the week's start (seconds
/// since 1970); `alive` the processes that run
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
    let file = DevHome::of(&tools).join("state/.board-shares.json");
    let answers = DevHome::of(&tools).join("sessions");
    let mut store = store_of(kept, &file, start);
    let before = kept.read(&file); // what the file holds: a new week's store is written even when empty
    let names = names_of(&answers, store.start, tz);
    add_names(kept, &answers, &mut store, &names);
    let running: HashSet<&str> = alive.iter().map(|p| p.pid.as_str()).collect();
    let since = Timestamp::from_second(store.start)?;
    let mut parts = PARTS;
    // the newest sessions first: the answer files newest first, each session once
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
    }; // + 0.0: an empty sum is -0.0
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

#[cfg(test)]
#[path = "tests/shares.rs"]
mod tests;

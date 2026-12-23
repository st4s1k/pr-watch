pub mod analyze;
pub mod engine;
pub mod scorecard;

use super::digadd::DigAdd;
use super::files::{self, put_unique};
use super::queueadd;
use super::refactorfind::read_answer;
use super::trace::TraceViews;
use crate::cmds::devhome::DevHome;
use crate::control::holds::Holds;
use crate::control::SessionHost;
use crate::error::IoAt;
use crate::program::Program;
use crate::queue::pairs::Pairs;
use crate::queue::priority::Priorities;
use crate::queue::Queue;
use crate::reader::holds::pause_id;
use crate::reader::items::Priority;
use crate::session::cmd::SessionCmd;
use crate::session::flags::Flags;
use crate::session::Opts;
use crate::ship::prw::Prw;
use crate::ship::release::ShipRelease as _;
use crate::ship::world::Real as Ship;
use crate::topics;
use crate::watchdog::daily::{OPTIMIZER, OPTIMIZER_TRIED};
use crate::Error;
use engine::{reopened_topic, AddResult, OptimizerEngine, OptimizerWorld, Places};
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};
use scorecard::{Scorecard, SCORECARD_FILE};
use serde_json::Value;
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const LANE: &str = "tools";
const TRACKED_LANES: [&str; 3] = ["app", "refactor", "tools"];
const PRW_LIMIT: Duration = Duration::from_secs(60);

pub fn existing_ids_in(pairs: &Pairs, lane: &str) -> Vec<String> {
    let mut ids = Vec::new();
    for dir in [
        lane.to_string(),
        format!("parked/{lane}"),
        format!("later/{lane}"),
    ] {
        ids.extend(pairs.in_dir(&dir).into_iter().map(|item| item.id));
    }
    ids
}

pub fn shipped_ids_in(q: &Queue, lane: &str) -> BTreeMap<String, String> {
    let folder = format!("done/{lane}");
    let prefix = format!("{folder}/");
    let log = q
        .branch
        .git(&[
            "log",
            "--format=%cs",
            "--name-only",
            "--diff-filter=A",
            "--",
            &folder,
        ])
        .stdout;
    let mut out = BTreeMap::new();
    let mut day = String::new();
    for line in log.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(id) = line
            .strip_prefix(&prefix)
            .and_then(|rest| rest.strip_suffix(".json"))
            .filter(|id| !id.contains('/'))
        {
            if !day.is_empty() {
                out.entry(id.to_string()).or_insert_with(|| day.clone());
            }
        } else if line.len() == 10 && line.as_bytes()[4] == b'-' && line.as_bytes()[7] == b'-' {
            day = line.to_string();
        }
    }
    out
}

pub fn shipped_sha_in(q: &Queue, lanes: &[&str], item_id: &str) -> Option<String> {
    for lane in lanes {
        let rel = format!("done/{lane}/{item_id}.json");
        let on_disk = q.pairs.root.join(&rel);
        let text = if let Ok(s) = fs::read_to_string(&on_disk) {
            Some(s)
        } else {
            let rev = q
                .branch
                .git(&["log", "-1", "--format=%H", "--diff-filter=A", "--", &rel])
                .stdout;
            let commit = rev.trim();
            if commit.is_empty() {
                None
            } else {
                let show = q.branch.git(&["show", &format!("{commit}:{rel}")]);
                show.ok().then_some(show.stdout)
            }
        };
        if let Some(sha) = text
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v["done"]["sha"].as_str().map(String::from))
            .filter(|s| !s.is_empty())
        {
            return Some(sha);
        }
    }
    None
}

pub fn version_holds_sha(repo: &Path, sha: &str, version: &str) -> Option<bool> {
    let tag = if version.starts_with('v') {
        version.to_string()
    } else {
        format!("v{version}")
    };
    let status = std::process::Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["merge-base", "--is-ancestor", sha, &tag])
        .status()
        .ok()?;
    match status.code() {
        Some(0) => Some(true),
        Some(1) => Some(false),
        _ => None,
    }
}

pub fn open_trace_keys_in(tools: &Path) -> Vec<String> {
    let dir = DevHome::of(tools).join("topics");
    let mut keys = Vec::new();
    for topic in topics::open(tools).into_iter().filter(|t| !t.closed()) {
        let Ok(text) = fs::read_to_string(dir.join(format!("{}.md", topic.stem))) else {
            continue;
        };
        for line in text.lines() {
            if let Some(rest) = line.trim().strip_prefix("Trace:") {
                let key = rest.trim();
                if !key.is_empty() {
                    keys.push(key.to_string());
                }
            }
        }
    }
    keys
}

pub fn add_item(q: &Queue, text: &str, high_priority: bool) -> AddResult {
    let added = queueadd::add_job_with_id(q, text, LANE, true);
    if added.ok && high_priority {
        let priorities = Priorities::of(q);
        let _ = priorities.locked(|| {
            let title = priorities.put(Priority::High, LANE, &added.id, "optimizer")?;
            priorities.say(Priority::High, LANE, &title, "optimizer");
            q.branch.save(&format!("priority high: {title}"));
            Ok::<(), Error>(())
        });
    }
    AddResult {
        ok: added.ok,
        id: added.id,
        said: added.said,
    }
}

pub fn open_topic(tools: &Path, topic: &str, text: &str) -> Result<(), Error> {
    let dir = DevHome::of(tools).join("topics");
    fs::create_dir_all(&dir).at("topic folder")?;
    let file = dir.join(format!("{topic}.md"));
    let Ok(old) = fs::read_to_string(&file) else {
        return put_unique(&file, text);
    };
    let closed = topics::read(tools, topic).is_some_and(|t| t.closed());
    if closed {
        put_unique(&file, &reopened_topic(&old, text))?;
    }
    Ok(())
}

pub fn open_waiting_topic(tools: &Path, topic: &str, text: &str, brief: &str) -> AddResult {
    let queued = open_topic(tools, topic, text).and_then(|()| DigAdd::add(tools, topic, brief));
    AddResult {
        ok: queued.is_ok(),
        id: topic.to_string(),
        said: match queued {
            Ok(()) => format!("opened topic {topic} and queued dig"),
            Err(why) => why.to_string(),
        },
    }
}

pub struct Real(Ship);

impl Real {
    pub fn at(tools: &Path) -> Real {
        Real(Ship::at(tools, ""))
    }

    fn scorecard_path(&self) -> PathBuf {
        DevHome::of(&self.0.q.tools)
            .join("state")
            .join(SCORECARD_FILE)
    }
}

impl OptimizerWorld for Real {
    fn today(&mut self) -> String {
        today()
    }

    fn paused(&mut self) -> bool {
        Holds::bars(
            &DevHome::of(&self.0.q.tools).join("state"),
            pause_id("optimizer"),
        )
        .is_some()
    }

    fn read_scorecard(&mut self) -> Result<Scorecard, Error> {
        Scorecard::read(&self.scorecard_path())
    }

    fn save_scorecard(&mut self, card: &Scorecard) {
        card.write(&self.scorecard_path());
    }

    fn existing_ids(&mut self) -> Vec<String> {
        TRACKED_LANES
            .iter()
            .flat_map(|lane| existing_ids_in(&self.0.q.pairs, lane))
            .collect()
    }

    fn shipped_ids(&mut self) -> BTreeMap<String, String> {
        let mut all = BTreeMap::new();
        for lane in TRACKED_LANES {
            for (id, day) in shipped_ids_in(&self.0.q, lane) {
                all.entry(id).or_insert(day);
            }
        }
        all
    }

    fn version_holds_fix(&mut self, item_id: &str, version: &str) -> Option<bool> {
        let sha = shipped_sha_in(&self.0.q, &TRACKED_LANES, item_id)?;
        version_holds_sha(&self.0.q.branch.repo, &sha, version)
    }

    fn open_trace_keys(&mut self) -> Vec<String> {
        open_trace_keys_in(&self.0.q.tools)
    }

    fn decisions(&mut self) -> String {
        fs::read_to_string(self.0.q.branch.repo.join("DECISIONS.md")).unwrap_or_default()
    }

    fn places(&mut self) -> Places {
        Places {
            tools: self.0.q.tools.display().to_string(),
            repo: self.0.q.branch.repo.display().to_string(),
        }
    }

    fn dig_bottleneck(&mut self, prompt: &str) -> Option<String> {
        let flags = Flags {
            pauses: Some(String::new()),
            ..Flags::default()
        };
        read_answer(&SessionCmd::start_as(
            &self.0.q.tools,
            &self.0.q.branch.repo,
            prompt,
            "optimizer",
            Opts::default(),
            flags,
        ))
    }

    fn add_tools_item(&mut self, text: &str, high_priority: bool) -> AddResult {
        add_item(&self.0.q, text, high_priority)
    }

    fn open_waiting_topic(&mut self, topic: &str, text: &str, brief: &str) -> AddResult {
        open_waiting_topic(&self.0.q.tools, topic, text, brief)
    }

    fn close_topic(&mut self, topic: &str, _note: &str) {
        let file = DevHome::of(&self.0.q.tools).join(format!("topics/{topic}.md"));
        let _ = fs::remove_file(&file);
    }

    fn say(&mut self, line: &str) {
        self.0.say(line);
    }
}

fn read_app_spans(tools: &Path) -> Option<Value> {
    Prw::ask(&Prw::path(tools), &["logs", "spans", "--json"], PRW_LIMIT).ok()
}

pub fn read_test_log_for_day_in(sessions: &Path, day: &str, tz: &TimeZone) -> String {
    let Ok(dir) = fs::read_dir(sessions) else {
        return String::new();
    };
    let mut logs: Vec<(bool, std::time::SystemTime, PathBuf)> = dir
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let is_suite = name.starts_with("suite-");
            if (!is_suite && !name.starts_with("cargo-"))
                || !Path::new(&name)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("log"))
            {
                return None;
            }
            let modified = e.metadata().ok()?.modified().ok()?;
            let ts = Timestamp::try_from(modified).ok()?;
            let log_day = ts.to_zoned(tz.clone()).strftime("%Y-%m-%d").to_string();
            (log_day == day).then_some((is_suite, modified, e.path()))
        })
        .collect();
    logs.sort_by_key(|l| (Reverse(l.0), Reverse(l.1)));
    logs.iter()
        .find_map(|(_, _, path)| {
            let text = fs::read_to_string(path).ok()?;
            text.contains("PASS [").then_some(text)
        })
        .unwrap_or_default()
}

fn read_test_log_for_day(tools: &Path, day: &str) -> String {
    read_test_log_for_day_in(
        &DevHome::of(tools).join("sessions"),
        day,
        Zoned::now().time_zone(),
    )
}

fn stamp_tried(tools: &Path) {
    let stamp = DevHome::of(tools).join("state").join(OPTIMIZER_TRIED);
    let _ = put_unique(&stamp, &format!("{}\n", Timestamp::now().as_second()));
}

fn today() -> String {
    Zoned::now().strftime("%Y-%m-%d").to_string()
}

pub fn run_rotation(tools: &Path, day: &str, host: &dyn SessionHost) {
    let said = start(tools, Some(day), host).unwrap_or_else(|why| why.to_string());
    files::say(tools, &format!("optimizer: {day}: {said}"));
}

fn latest_trace(tools: &Path) -> (String, String) {
    let state = DevHome::of(tools).join("state");
    let live = fs::read_to_string(state.join("trace.log")).unwrap_or_default();
    if !live.trim().is_empty() {
        return (today(), live);
    }
    let archive = state.join("archive");
    let mut days: Vec<String> = fs::read_dir(&archive)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let rest = name.strip_prefix("trace-")?;
            rest.strip_suffix(".log.gz")
                .or_else(|| rest.strip_suffix(".log"))
                .map(String::from)
        })
        .collect();
    days.sort();
    days.dedup();
    if let Some(day) = days.pop() {
        if let Ok(text) = TraceViews::archived(&archive, &day) {
            return (day, text);
        }
    }
    (today(), String::new())
}

pub fn start(tools: &Path, day: Option<&str>, host: &dyn SessionHost) -> Result<String, Error> {
    if host.has(OPTIMIZER) {
        return Ok("an optimizer pass already runs".into());
    }
    let day = day.map_or_else(String::new, |d| format!(" --day {d}"));
    host.start(
        OPTIMIZER,
        &format!("LANE=tools {} optimizer{day}", Program::utility_line(tools)),
    );
    if !host.has(OPTIMIZER) {
        return Err(Error::Failed(
            "session host did not start the optimizer".into(),
        ));
    }
    Ok(format!(
        "optimizer started: {}",
        crate::control::attach_hint(OPTIMIZER)
    ))
}

fn pass(tools: &Path, day: &str, trace: &str) {
    let app_spans = read_app_spans(tools);
    let cargo_log = read_test_log_for_day(tools, day);
    OptimizerEngine::pass(
        &mut Real(Ship::at(tools, "")),
        trace,
        day,
        app_spans.as_ref(),
        &cargo_log,
    );
    stamp_tried(tools);
}

pub fn main(tools: &Path, args: &[String]) -> i32 {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        [] => {
            let (day, trace) = latest_trace(tools);
            pass(tools, &day, &trace);
            0
        }
        ["--day", day] => {
            let archive = DevHome::of(tools).join("state/archive");
            match TraceViews::archived(&archive, day) {
                Ok(trace) => {
                    pass(tools, day, &trace);
                    0
                }
                Err(why) => {
                    eprintln!("optimizer: {why}");
                    1
                }
            }
        }
        ["start"] => match crate::control::mux(tools).and_then(|host| start(tools, None, &host)) {
            Ok(said) => {
                println!("{said}");
                0
            }
            Err(why) => {
                eprintln!("{why}");
                1
            }
        },
        _ => {
            eprintln!("optimizer: unknown arguments {}", words.join(" "));
            2
        }
    }
}

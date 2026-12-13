use super::digadd::DigAdd;
use super::files::{age_of, put_beside};
use super::queueadd;
use super::refactorfind::{ask, worst_first, Kind, Measure, MOST_ITEMS};
use super::tracetally::{Tally, TraceDay};
use crate::cmds::devhome::DevHome;
use crate::control::holds::Holds;
use crate::control::logs::DaySpans;
use crate::queue::pairs::Pairs;
use crate::queue::text::slug;
use crate::reader::holds::pause_id;
use crate::reader::jobclock::WEEK;
use crate::ship::release::ShipRelease as _;
use crate::ship::world::Real as Ship;
use crate::topics;
use prw_core::trace::Line;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const LANE: &str = "tools";
const TOP: usize = 3;
const FAILS: u64 = 2;
const REFUSALS: u64 = 5;
const WAIT_BUDGET_MIN: u64 = 30;
const COOLDOWN_SECS: i64 = WEEK;
const DONE_COOLDOWN_SECS: u64 = 7 * 86_400;
const SEEN_FILE: &str = "trace-seen.json";
const DECISION: &str = "PR Watch measures itself with tracing spans, kept a week; slow parts become bugs through Errors triage (2026-11-27).";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenEntry {
    pub at: i64,
    pub number: u64,
}

pub trait ToolsPassWorld {
    fn existing_ids(&mut self) -> Vec<String>;
    fn open_trace_keys(&mut self) -> Vec<String>;
    fn seen(&mut self) -> BTreeMap<String, SeenEntry>;
    fn save_seen(&mut self, seen: &BTreeMap<String, SeenEntry>);
    fn now(&mut self) -> i64;
    fn paused(&mut self) -> bool;
    fn add(&mut self, text: &str) -> (bool, String);
    fn open_dig(&mut self, topic: &str, text: &str, brief: &str) -> (bool, String);
    fn say(&mut self, line: &str);
}

fn step_budget_min(step: &str) -> Option<u64> {
    match step {
        "session:build" => Some(60),
        "session:plan" => Some(20),
        s if s.starts_with("session:") => Some(30),
        "cargo" => Some(45),
        "ship" => Some(30),
        _ => None,
    }
}

fn tokens_budget_k(kind: &str) -> Option<u64> {
    match kind {
        "session:build" => Some(15_000),
        "session:plan" => Some(5_000),
        k if k.starts_with("session:") => Some(8_000),
        "reply" => Some(2_000),
        k if k.starts_with("agent:") => Some(3_000),
        _ => None,
    }
}

fn top(kind: Kind, found: impl Iterator<Item = (String, u64)>) -> Vec<Measure> {
    let mut found: Vec<Measure> = found
        .filter(|(_, number)| *number > 0)
        .map(|(what, number)| Measure { kind, what, number })
        .collect();
    found.sort_by_key(|m| Reverse(m.number));
    found.truncate(TOP);
    found
}

fn step_breaches(day: &TraceDay<'_>) -> Vec<Measure> {
    let mut found = vec![];
    for (step, mut vals) in day.samples(|line, self_ms| {
        (line.name != "stream").then(|| (TraceDay::step_of(line), self_ms))
    }) {
        if step == "wait:gate" || step == "wait:paused" {
            continue;
        }
        if step.starts_with("wait:") {
            let total_ms: u64 = vals.iter().copied().sum();
            if total_ms > WAIT_BUDGET_MIN * 60_000 {
                found.push((step, (total_ms + 30_000) / 60_000));
            }
        } else if let Some(budget_min) = step_budget_min(&step) {
            let p95_ms = TraceDay::p95(&mut vals);
            if p95_ms > budget_min * 60_000 {
                found.push((step, (p95_ms + 30_000) / 60_000));
            }
        }
    }
    top(Kind::Step, found.into_iter())
}

fn token_breaches(day: &TraceDay<'_>) -> Vec<Measure> {
    let found = day
        .token_samples()
        .into_iter()
        .filter_map(|(kind, mut vals)| {
            let budget_k = tokens_budget_k(&kind)?;
            let p95 = TraceDay::p95(&mut vals);
            (p95 > budget_k * 1000).then(|| (kind, (p95 + 500) / 1000))
        });
    top(Kind::Tokens, found)
}

pub fn measures(lines: &[Line]) -> Vec<Measure> {
    let day = TraceDay(lines);
    let fails = day.tally(|line| {
        TraceDay::failed(line).then(|| match TraceDay::text_of(line, "item") {
            "" => TraceDay::step_of(line),
            item => format!(
                "{} of {}",
                TraceDay::step_of(line),
                item.trim_end_matches('.')
            ),
        })
    });
    let refusals = day.tally(|line| {
        (line.name == "hook" && TraceDay::text_of(line, "verdict") == "deny").then(|| {
            format!(
                "{} {}",
                TraceDay::text_of(line, "hook"),
                TraceDay::text_of(line, "rule")
            )
            .trim_end()
            .to_string()
        })
    });
    let often = |found: Vec<(String, Tally)>, least: u64| {
        found
            .into_iter()
            .filter(move |(_, tally)| tally.count >= least)
            .map(|(what, tally)| (what, tally.count))
    };
    worst_first(vec![
        step_breaches(&day),
        token_breaches(&day),
        top(Kind::Fails, often(fails, FAILS)),
        top(Kind::Refusals, often(refusals, REFUSALS)),
    ])
}

pub fn trace_key(m: &Measure) -> String {
    format!("{}:{}", ask(m).0, m.what)
}

pub fn in_cooldown(seen: &BTreeMap<String, SeenEntry>, key: &str, number: u64, now: i64) -> bool {
    seen.get(key).is_some_and(|entry| {
        entry.at + COOLDOWN_SECS > now && number.saturating_mul(4) <= entry.number.saturating_mul(5)
    })
}

pub fn trace_topic(m: &Measure, day: &str) -> Option<(String, String, String, String)> {
    if m.number == 0 || !matches!(m.kind, Kind::Step | Kind::Tokens) {
        return None;
    }
    let (kind, title, gain) = ask(m);
    let key = trace_key(m);
    let topic = slug(&format!("trace-{kind}-{}", m.what));
    let text = format!(
        "# {topic}\n\n\
         Trace of {day}: {} hit {gain}.\n\
         State: waiting. Opened: {day}\n\
         Trace: {key}\n\n\
         ## Facts\n\n\
         - Found by the finder's tools pass over the trace of {day}: {kind} {}, {gain}.\n\
         - `prw-dev run trace sums --day {day}` and `prw-dev run trace tokens --day {day}` show the day's spans.\n\
         - Follows: DECISIONS \"{DECISION}\"\n",
        m.what, m.what
    );
    let brief = format!(
        "Investigate {} ({gain}) from trace of {day}; check prw-dev run trace sums and tokens --day {day}",
        m.what
    );
    Some((topic, title, text, brief))
}

pub fn tools_item(m: &Measure, day: &str) -> Option<(String, String, String)> {
    if m.number == 0 || matches!(m.kind, Kind::Step | Kind::Tokens) {
        return None;
    }
    let (kind, title, gain) = ask(m);
    let text = format!(
        "**{title}** *(S · bug)* Found by the finder's tools pass over the trace of {day}: {kind} {}, {}. `prw-dev run trace --day {day}` shows its spans.\n\
         Gain: {gain}; say the new number in the commit.\n\
         Follows: DECISIONS \"{DECISION}\"\n",
        m.what, m.number
    );
    Some((slug(&title), title, text))
}

pub fn existing_ids_in(pairs: &Pairs, lane: &str) -> Vec<String> {
    let mut ids = Vec::new();
    for dir in [
        lane.to_string(),
        format!("parked/{lane}"),
        format!("later/{lane}"),
    ] {
        ids.extend(pairs.in_dir(&dir).into_iter().map(|item| item.id));
    }
    let done_dir = format!("done/{lane}");
    for item in pairs.in_dir(&done_dir) {
        let path = pairs.root.join(format!("{done_dir}/{}.json", item.id));
        if age_of(&path).is_some_and(|age| age < DONE_COOLDOWN_SECS) {
            ids.push(item.id);
        }
    }
    ids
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

pub fn read_seen(path: &Path) -> BTreeMap<String, SeenEntry> {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn write_seen(path: &Path, seen: &BTreeMap<String, SeenEntry>) {
    if let Ok(json) = serde_json::to_string_pretty(seen) {
        let _ = put_beside(path, &format!("{json}\n"));
    }
}

pub fn pass(w: &mut dyn ToolsPassWorld, text: &str, day: &str) {
    if w.paused() {
        return w.say("finder: paused, no tools items from the trace");
    }
    let lines: Vec<Line> = text.lines().filter_map(Line::parse).collect();
    let mut existing = w.existing_ids();
    let mut open_keys = w.open_trace_keys();
    let mut seen = w.seen();
    let now = w.now();
    let found = measures(&lines);
    let mut went = 0;
    let mut tried = 0;
    let mut changed = false;
    for m in &found {
        let key = trace_key(m);
        if in_cooldown(&seen, &key, m.number, now) || open_keys.contains(&key) {
            continue;
        }
        let outcome = if matches!(m.kind, Kind::Step | Kind::Tokens) {
            let Some((topic, title, topic_text, brief)) = trace_topic(m, day) else {
                continue;
            };
            if existing.contains(&slug(&title)) {
                continue;
            }
            tried += 1;
            let (ok, said) = w.open_dig(&topic, &topic_text, &brief);
            w.say(&format!("finder: {title} {said}"));
            if ok {
                open_keys.push(key.clone());
            }
            ok
        } else {
            let Some((id, title, item_text)) = tools_item(m, day) else {
                continue;
            };
            if existing.contains(&id) {
                continue;
            }
            tried += 1;
            let (ok, said) = w.add(&item_text);
            w.say(&format!("finder: {title} {said}"));
            if ok {
                existing.push(id);
            }
            ok
        };
        if outcome {
            seen.insert(
                key,
                SeenEntry {
                    at: now,
                    number: m.number,
                },
            );
            changed = true;
            went += 1;
            if went == MOST_ITEMS {
                break;
            }
        }
    }
    if changed {
        seen.retain(|_, entry| entry.at + COOLDOWN_SECS > now);
        w.save_seen(&seen);
    }
    if tried == 0 {
        w.say(&format!(
            "finder: the trace of {day} shows nothing new to queue"
        ));
    }
}

struct Real(Ship);

impl ToolsPassWorld for Real {
    fn existing_ids(&mut self) -> Vec<String> {
        existing_ids_in(&self.0.q.pairs, LANE)
    }

    fn open_trace_keys(&mut self) -> Vec<String> {
        open_trace_keys_in(&self.0.q.tools)
    }

    fn seen(&mut self) -> BTreeMap<String, SeenEntry> {
        read_seen(&DevHome::of(&self.0.q.tools).join("state").join(SEEN_FILE))
    }

    fn save_seen(&mut self, seen: &BTreeMap<String, SeenEntry>) {
        write_seen(
            &DevHome::of(&self.0.q.tools).join("state").join(SEEN_FILE),
            seen,
        );
    }

    fn now(&mut self) -> i64 {
        jiff::Timestamp::now().as_second()
    }

    fn paused(&mut self) -> bool {
        Holds::read(&DevHome::of(&self.0.q.tools).join("state"))
            .paused
            .contains_key(pause_id("finder"))
    }

    fn add(&mut self, text: &str) -> (bool, String) {
        queueadd::add_job(&self.0.q, text, LANE, false)
    }

    fn open_dig(&mut self, topic: &str, text: &str, brief: &str) -> (bool, String) {
        let topics_dir = DevHome::of(&self.0.q.tools).join("topics");
        if let Err(err) = fs::create_dir_all(&topics_dir) {
            return (false, format!("topic folder failed: {err}"));
        }
        let file = topics_dir.join(format!("{topic}.md"));
        if !file.exists() {
            if let Err(err) = put_beside(&file, text) {
                return (false, format!("topic write failed: {err}"));
            }
        }
        match DigAdd::add(&self.0.q.tools, topic, brief) {
            Ok(()) => (true, format!("opened topic {topic} and queued dig")),
            Err(why) => (false, format!("dig not queued: {why}")),
        }
    }

    fn say(&mut self, line: &str) {
        self.0.say(line);
    }
}

pub fn run(tools: &Path, spans: &DaySpans) {
    pass(&mut Real(Ship::at(tools, "")), &spans.text, &spans.day);
}

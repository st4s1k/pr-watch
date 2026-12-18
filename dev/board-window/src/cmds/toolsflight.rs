use super::files;
use crate::cmds::devhome::DevHome;
use crate::reader::holds::iso;
use crate::reader::{items, Kept};
use crate::standing::{self, CheckKind, Stage, Standing, ToolsFailed, ToolsMeta, SCHEMA_VERSION};
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

pub const STAGES: [&str; 5] = ["build", "check", "merge", "live", "done"];
pub const USAGE: &str = "tools-flight <stage> [--item TITLE] [--note WORDS] [--link URL] [--branch NAME] [--by hand|runner] [--if STAGE]";
const SESSION: &str = "building";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub title: String,
    pub size: String,
    pub kind: String,
}

#[derive(Debug, PartialEq)]
pub enum Moved {
    Skip,
    Refused(String),
    Record(Map<String, Value>),
}

pub fn arg(args: &[String], name: &str, fallback: &str) -> String {
    let at = args
        .iter()
        .position(|a| a == name)
        .filter(|i| i + 1 < args.len());
    at.map_or(fallback.to_string(), |i| args[i + 1].clone())
}

fn no_dots(s: &str) -> &str {
    s.trim_end_matches('.')
}

fn text(v: Option<&Value>) -> &str {
    v.and_then(Value::as_str).unwrap_or("")
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null | Value::Bool(false)) => false,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Number(n)) => n.as_f64() != Some(0.0),
        Some(_) => true,
    }
}

pub fn find_item(start: &str, items: &[Found]) -> Found {
    let want = no_dots(start);
    let whole = items.iter().find(|one| no_dots(&one.title) == want);
    let any = whole.or_else(|| items.iter().find(|one| one.title.starts_with(want)));
    any.cloned().unwrap_or_else(|| Found {
        title: start.to_string(),
        size: String::new(),
        kind: String::new(),
    })
}

pub fn moved(
    mut old: Map<String, Value>,
    args: &[String],
    find: &dyn Fn(&str) -> Found,
    when: &str,
) -> Moved {
    let stage = args.first().map_or("", String::as_str);
    let only_if = arg(args, "--if", "");
    if !only_if.is_empty() && text(old.get("stage")) != only_if {
        return Moved::Skip;
    }
    let item = arg(args, "--item", "");
    if !item.is_empty() {
        let Found { title, size, kind } = find(&item);
        if no_dots(&title) != no_dots(text(old.get("item"))) {
            old = Map::new();
        }
        let keep = |name: &str, new: String| {
            if new.is_empty() {
                Value::String(text(old.get(name)).to_string())
            } else {
                Value::String(new)
            }
        };
        let (size, kind) = (keep("size", size), keep("kind", kind));
        let by = old
            .get("by")
            .filter(|b| !b.is_null())
            .cloned()
            .unwrap_or_else(|| "runner".into());
        old.extend([
            ("item".to_string(), title.into()),
            ("size".to_string(), size),
            ("kind".to_string(), kind),
            ("by".to_string(), by),
        ]);
    }
    if !truthy(old.get("item")) {
        return Moved::Refused("no item in flight: name it with --item".to_string());
    }
    let mut at = old
        .get("at")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let came = text(old.get("stage")) != stage;
    let afresh = stage == "build"
        && (came || !item.is_empty() || arg(args, "--note", "").starts_with(SESSION));
    if afresh {
        at.clear();
        old.remove("held");
    }
    if came || afresh {
        at.insert(stage.to_string(), when.into());
    } else if !at.contains_key(stage) {
        let since = old.get("since").filter(|s| truthy(Some(s))).cloned();
        at.insert(stage.to_string(), since.unwrap_or_else(|| when.into()));
    }
    let by = old
        .get("by")
        .and_then(Value::as_str)
        .unwrap_or("runner")
        .to_string();
    let branch = arg(args, "--branch", text(old.get("branch")));
    let mut record = old;
    record.insert("stage".into(), stage.into());
    record.insert("since".into(), at[stage].clone());
    record.insert("note".into(), arg(args, "--note", "").into());
    record.insert("link".into(), arg(args, "--link", "").into());
    record.insert("branch".into(), branch.into());
    record.insert("by".into(), arg(args, "--by", &by).into());
    record.insert("at".into(), Value::Object(at));
    record.remove("failed");
    let failed = arg(args, "--failed", "");
    if !failed.is_empty() {
        record.insert(
            "failed".into(),
            serde_json::json!({"what": failed, "at": when}),
        );
    }
    Moved::Record(record)
}

pub fn flight_line(r: &Map<String, Value>) -> String {
    let note = text(r.get("note"));
    format!(
        "{} · {}{}",
        text(r.get("item")),
        text(r.get("stage")),
        if note.is_empty() {
            String::new()
        } else {
            format!(" · {note}")
        }
    )
}

fn queued(tools: &Path) -> Vec<Found> {
    let listed = items::fields_in(
        &mut Kept::default(),
        &DevHome::of(tools).join("queue"),
        "tools",
    );
    listed
        .rows
        .into_iter()
        .map(|(i, _, _)| Found {
            title: i.title,
            size: i.size.word().to_string(),
            kind: i.kind.word().to_string(),
        })
        .collect()
}

fn legacy_stage(stage: Stage) -> &'static str {
    match stage {
        Stage::Plan | Stage::Build | Stage::Review => "build",
        Stage::Check | Stage::Tests | Stage::Fix => "check",
        Stage::Merge | Stage::Push | Stage::Rebase => "merge",
        Stage::Live | Stage::Release => "live",
        Stage::Idle | Stage::Suite | Stage::Triage | Stage::HealthCheck => "done",
    }
}

fn standing_stage(stage: &str, note: &str) -> (Stage, Option<CheckKind>) {
    match stage {
        "build" => (Stage::from_plan_note(note), None),
        "check" if note.contains("fix session") || note.contains("build session") => {
            (Stage::Fix, None)
        }
        "check" => (Stage::Check, Some(CheckKind::Cargo)),
        "merge" => (Stage::Merge, None),
        "live" => (Stage::Live, None),
        _ => (Stage::Idle, None),
    }
}

fn iso_at(secs: i64) -> String {
    Timestamp::from_second(secs).map_or_else(
        |_| String::new(),
        |t| {
            t.to_zoned(TimeZone::system())
                .strftime("%Y-%m-%dT%H:%M:%S%:z")
                .to_string()
        },
    )
}

fn record_from_standing(s: &Standing) -> Map<String, Value> {
    let mut m = Map::new();
    let meta = s.tools.clone().unwrap_or_default();
    m.insert("item".into(), Value::String(s.item.clone()));
    m.insert("stage".into(), Value::String(legacy_stage(s.stage).into()));
    if s.since > 0 {
        m.insert("since".into(), Value::String(iso_at(s.since)));
    }
    m.insert("size".into(), Value::String(meta.size));
    m.insert("kind".into(), Value::String(meta.kind));
    if !meta.by.is_empty() {
        m.insert("by".into(), Value::String(meta.by));
    }
    m.insert("note".into(), Value::String(meta.note));
    m.insert("link".into(), Value::String(meta.link));
    m.insert("branch".into(), Value::String(meta.branch));
    if !meta.at_stages.is_empty() {
        let at = meta
            .at_stages
            .into_iter()
            .map(|(k, v)| (k, Value::String(v)))
            .collect();
        m.insert("at".into(), Value::Object(at));
    }
    if !meta.held.is_empty() {
        let held = meta
            .held
            .into_iter()
            .map(|(k, v)| (k, Value::from(v)))
            .collect();
        m.insert("held".into(), Value::Object(held));
    }
    if let Some(f) = meta.failed {
        m.insert(
            "failed".into(),
            serde_json::json!({"what": f.what, "at": f.at}),
        );
    }
    m
}

fn worker_of_path(path: &Path) -> String {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name.strip_prefix("standing-")
        .and_then(|s| s.strip_suffix(".json"))
        .filter(|s| !s.is_empty())
        .unwrap_or("tools")
        .to_string()
}

fn standing_from_record(
    path: &Path,
    record: &Map<String, Value>,
    old: Option<&Standing>,
    now: i64,
) -> Standing {
    let stage_str = text(record.get("stage"));
    let note = text(record.get("note")).to_string();
    let (stage, check_kind) = standing_stage(stage_str, &note);
    let since = text(record.get("since"));
    let since_sec = iso(since).map_or(now, |t| t.as_second());
    let at_stages = record
        .get("at")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
        .collect::<BTreeMap<_, _>>();
    let held = record
        .get("held")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(k, v)| Some((k.clone(), v.as_u64()?)))
        .collect::<BTreeMap<_, _>>();
    let failed = record
        .get("failed")
        .and_then(Value::as_object)
        .map(|f| ToolsFailed {
            what: text(f.get("what")).to_string(),
            at: text(f.get("at")).to_string(),
        });
    let item = text(record.get("item")).to_string();
    let waits = old
        .filter(|prev| prev.item == item && stage != Stage::Idle)
        .and_then(|prev| prev.waits);
    Standing {
        version: SCHEMA_VERSION,
        lane: "tools".to_string(),
        worker: worker_of_path(path),
        item,
        stage,
        check_kind,
        since: since_sec,
        waits,
        stop: None,
        pid: old.map_or(0, |prev| prev.pid),
        at: now,
        tools: Some(ToolsMeta {
            size: text(record.get("size")).to_string(),
            kind: text(record.get("kind")).to_string(),
            by: text(record.get("by")).to_string(),
            note,
            link: text(record.get("link")).to_string(),
            branch: text(record.get("branch")).to_string(),
            at_stages,
            held,
            failed,
        }),
    }
}

pub fn main(tools: &Path, args: &[String]) -> i32 {
    let stage = args.first().map_or("", String::as_str);
    if !STAGES.contains(&stage) && stage != "clear" {
        eprintln!("{USAGE}");
        return 1;
    }
    let default = DevHome::of(tools).join("state/standing-tools.json");
    let path = arg(args, "--to", &default.display().to_string());
    let path = Path::new(&path);
    if stage == "clear" {
        if let Some(mut prev) = Standing::read(path) {
            let now = standing::now_seconds();
            prev.item.clear();
            prev.stage = Stage::Idle;
            prev.check_kind = None;
            prev.waits = None;
            prev.stop = None;
            prev.tools = None;
            prev.since = now;
            prev.at = now;
            if let Err(why) = prev.write(path) {
                eprintln!("{why}");
                return 1;
            }
        }
        return 0;
    }
    let find = |start: &str| find_item(start, &queued(tools));
    let when = jiff::Zoned::now()
        .strftime("%Y-%m-%dT%H:%M:%S%:z")
        .to_string();
    let existing = Standing::read(path);
    let old = existing
        .as_ref()
        .map(record_from_standing)
        .unwrap_or_else(|| files::object(path));
    match moved(old, args, &find, &when) {
        Moved::Skip => 0,
        Moved::Refused(why) => {
            eprintln!("{why}");
            1
        }
        Moved::Record(record) => {
            let standing =
                standing_from_record(path, &record, existing.as_ref(), standing::now_seconds());
            if let Err(why) = standing.write(path) {
                eprintln!("{why}");
                return 1;
            }
            println!("{}", flight_line(&record));
            0
        }
    }
}

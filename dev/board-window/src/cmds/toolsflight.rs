use super::files;
use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::reader::{items, Kept};
use serde_json::{Map, Value};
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

fn write(path: &Path, record: &Map<String, Value>) -> Result<(), Error> {
    let folder = path.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(folder) = folder {
        std::fs::create_dir_all(folder)?;
    }
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let tmp = path.with_file_name(format!(".tools-flight.{}.{ms}.tmp", std::process::id()));
    files::put(
        path,
        &tmp,
        &(files::pretty(&Value::Object(record.clone())) + "\n"),
    )
}

pub fn main(tools: &Path, args: &[String]) -> i32 {
    let stage = args.first().map_or("", String::as_str);
    if !STAGES.contains(&stage) && stage != "clear" {
        eprintln!("{USAGE}");
        return 1;
    }
    let default = DevHome::of(tools).join("state/tools-flight.json");
    let path = arg(args, "--to", &default.display().to_string());
    let path = Path::new(&path);
    if stage == "clear" {
        let _ = std::fs::remove_file(path);
        return 0;
    }
    let find = |start: &str| find_item(start, &queued(tools));
    let when = jiff::Zoned::now()
        .strftime("%Y-%m-%dT%H:%M:%S%:z")
        .to_string();
    match moved(files::object(path), args, &find, &when) {
        Moved::Skip => 0,
        Moved::Refused(why) => {
            eprintln!("{why}");
            1
        }
        Moved::Record(record) => {
            if let Err(why) = write(path, &record) {
                eprintln!("{why}");
                return 1;
            }
            println!("{}", flight_line(&record));
            0
        }
    }
}

// `prw-dev run tools-flight <stage> [--item TITLE] [--note WORDS] [--link URL] [--branch NAME] [--by hand|runner] [--if STAGE]
// [--failed WHAT] [--to FILE]`: what a tools build is doing now, for the dev board's Dev tools fold
// (its In flight). Whoever builds a tools item (the tools runner or someone by hand) runs it as each
// stage begins:
//
//   build   the item is being built            check   its tests, the type check, the plugin check
//   merge   it goes onto main and is pushed (--note says on what it waits: "waits for the layout switch")
//   live    on main; it waits for the clone to take it, or for the runners' restart (--note says what waits)
//   done    it is live (the board reloads by itself when its files change)
//   clear   nothing is in flight any more (the item was parked): the record goes
//
// --item names a new item by its title, or the start of it: its full title, size and kind come from the queue folder's item.
// Without --item the stage moves on for the item already there. --by says who builds it, the board's "built by the tools
// runner" or "built by hand" (a new item: runner unless named; then kept). --if: only when the item is at that stage now (the
// tools runner's "done" once its restart is over). --link: a web page for the stage, as the note, kept only by the call that
// names it. --failed: the check failed on WHAT ("tests", "type check") and a fix session is on it; the record keeps the
// failure's time (failed.at) for the board, and only the call that names it (the next check call, or another stage, drops it).
// Writes state/tools-flight.json (--to another file) whole: a temp file beside it, then a rename. Each stage keeps when it
// began (at), so the board says how long each took. Build starts afresh at each part of an item built in parts and again
// when its build session begins: the times and the pauses of the part before go, so Build never ends before it began.
use super::files;
use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::reader::{items, Kept};
use serde_json::{Map, Value};
use std::path::Path;

pub const STAGES: [&str; 5] = ["build", "check", "merge", "live", "done"];
pub const USAGE: &str = "tools-flight <stage> [--item TITLE] [--note WORDS] [--link URL] [--branch NAME] [--by hand|runner] [--if STAGE]";
/// How the note of a build call starts when its build session begins (the runner's "building", "building again", after
/// "planning"): Build counts from that call
const SESSION: &str = "building";

/// An item's title, size and kind
pub type Found = (String, String, String);

/// What `moved` decides
#[derive(Debug, PartialEq)]
pub enum Moved {
    Skip,
    Refused(String),
    Record(Map<String, Value>),
}

/// The value after `name` in the command line (not its last word), else `fallback`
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

/// Whether a JSON value is more than nothing: not null, false, 0 or ""
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) | Some(Value::Bool(false)) => false,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Number(n)) => n.as_f64() != Some(0.0),
        Some(_) => true,
    }
}

/// (title, size, kind) of the queue folder's item whose title starts so; (start, "", "") when none does
pub fn find_item(start: &str, items: &[Found]) -> Found {
    let want = no_dots(start);
    let whole = items.iter().find(|(t, _, _)| no_dots(t) == want); // the whole title first
    let any = whole.or_else(|| items.iter().find(|(t, _, _)| t.starts_with(want)));
    any.cloned()
        .unwrap_or_else(|| (start.to_string(), String::new(), String::new()))
}

/// The record after `args` (its stage first), from the one there (`old`, empty for none): `Skip` when --if names another
/// stage; `Refused` when no item is in flight. `find`: an item named by its start, from the queue folder. `when`: now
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
        let (title, size, kind) = find(&item);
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
    // Build starts afresh when a part begins (a move to build, or the item named again) and when its build session does
    let afresh = stage == "build"
        && (came || !item.is_empty() || arg(args, "--note", "").starts_with(SESSION));
    if afresh {
        at.clear(); // the check, merge, live and done times left are the part before's
        old.remove("held"); // and so is the time a pause held it
    }
    if came || afresh {
        at.insert(stage.to_string(), when.into());
    } else if !at.contains_key(stage) {
        let since = old.get("since").filter(|s| truthy(Some(s))).cloned(); // the same stage again: a new note, the same start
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

/// What the call prints: the item, its stage, its note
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

/// The tools lane's queued items: title, size and kind
fn queued(tools: &Path) -> Vec<Found> {
    let listed = items::fields_in(
        &mut Kept::default(),
        &DevHome::of(&tools).join("queue"),
        "tools",
    );
    listed
        .rows
        .into_iter()
        .map(|(i, _, _)| {
            (
                i.title,
                i.size.word().to_string(),
                i.kind.word().to_string(),
            )
        })
        .collect()
}

/// A record put whole in `path`: a temp file beside it, then a rename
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

/// `tools-flight <stage> ...`: the record moved; exit 0 done, 1 a wrong stage or no item in flight
pub fn main(tools: &Path, args: &[String]) -> i32 {
    let stage = args.first().map_or("", String::as_str);
    if !STAGES.contains(&stage) && stage != "clear" {
        eprintln!("{USAGE}");
        return 1;
    }
    let default = DevHome::of(&tools).join("state/tools-flight.json");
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

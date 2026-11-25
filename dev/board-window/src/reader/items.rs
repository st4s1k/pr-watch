// A queue item as the item files give it (it was devboard/hooks/reader/item.ts, which checked the same fields): one
// <id>.json per item in dev/queue/<folder>/ or parked|later|done/<folder>/, with the .md its `content` names. Typed:
// serde checks the shapes (a size, a kind, no unknown key), `check` the rest. A file that fails says why in one line.
// The Queue (queue.rs) reads its lanes with the same Item (part 6 of the read in Rust).
use super::holds::{PAUSE_ROWS, RUNNERS};
pub use super::sizes::{Kind, Size};
use super::Kept;
use crate::room::plain;
use crate::Error;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// When and why an item was parked or cut
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Why {
    pub at: String,
    pub why: String,
}

/// What finished an item: its commit, its release, or both
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Done {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// One part of an item built in steps
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done: Option<String>,
}

/// An item as its file is written: the fields in this order, a missing one and an empty list left out (item.ts's toJson)
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub size: Size,
    pub kind: Kind,
    pub lane: String,
    pub content: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub queued: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub confirmed: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waits: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<Step>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valuable: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parked: Option<Why>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut: Option<Why>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done: Option<Done>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vip: Option<bool>,
}

impl Item {
    /// When the item was queued (this Mac's time); none with none, or a date that is not one
    pub(crate) fn queued_at(&self) -> Option<i64> {
        let at: jiff::civil::DateTime = self.queued.as_deref()?.replace(' ', "T").parse().ok()?;
        Some(
            at.to_zoned(jiff::tz::TimeZone::system())
                .ok()?
                .timestamp()
                .as_second(),
        )
    }
}

/// What a folder gave: its rows, and a line for each file that could not be read (shown in red, counted in the header)
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Listed<T> {
    pub rows: Vec<T>,
    #[serde(default)]
    pub bad: Vec<String>,
}

impl<T> Default for Listed<T> {
    fn default() -> Self {
        Listed {
            rows: vec![],
            bad: vec![],
        }
    }
}

/// The runners' lanes: (queue folder, key in the read), in the board's order
pub(crate) fn lanes() -> impl Iterator<Item = (&'static str, &'static str)> {
    PAUSE_ROWS.into_iter().take(RUNNERS)
}

fn is_line(t: &str) -> bool {
    !t.trim().is_empty() && !t.contains('\n')
}

pub(super) fn is_id(t: &str) -> bool {
    let mut chars = t.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

fn is_path(t: &str) -> bool {
    t.starts_with("items/") && t.ends_with(".md") && t.len() > 9 && !t.split('/').any(|p| p == "..")
}

fn is_at(t: &str) -> bool {
    let b = t.as_bytes();
    b.len() == 16
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b' ',
            13 => *c == b':',
            _ => c.is_ascii_digit(),
        })
}

pub(crate) fn is_sha(t: &str) -> bool {
    (7..=40).contains(&t.len()) && t.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

pub(crate) fn is_version(t: &str) -> bool {
    let parts: Vec<&str> = t.strip_prefix('v').unwrap_or("").split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit()))
}

fn line(name: &str, v: &str) -> Option<String> {
    (!is_line(v)).then(|| format!("{name} is not one non-empty line"))
}

fn lines(name: &str, v: &[String]) -> Option<String> {
    v.iter().find_map(|x| line(name, x))
}

fn at(name: &str, v: &str) -> Option<String> {
    (!is_at(v)).then(|| format!("{name} \"{v}\" is not a time YYYY-MM-DD HH:MM"))
}

fn ids(name: &str, v: &[String]) -> Option<String> {
    v.iter()
        .find(|x| !is_id(x))
        .map(|x| format!("{name} \"{x}\" is not an item id"))
}

fn needs_fault(v: &[String]) -> Option<String> {
    v.iter()
        .find(|x| !super::parts::is_need(x))
        .map(|x| format!("needs \"{x}\" is not an item id"))
}

/// A list of at least one path items/….md
fn paths(name: &str, v: &[String]) -> Option<String> {
    if v.is_empty() {
        return Some(format!("{name} is not a list of paths items/….md"));
    }
    v.iter()
        .find(|x| !is_path(x))
        .map(|x| format!("{name} \"{x}\" is not a path items/….md"))
}

fn why_fault(name: &str, w: &Option<Why>) -> Option<String> {
    let w = w.as_ref()?;
    at(&format!("{name}.at"), &w.at).or_else(|| line(&format!("{name}.why"), &w.why))
}

fn step_fault(s: &Step) -> Option<String> {
    ids("steps", std::slice::from_ref(&s.id))
        .or_else(|| line("a step's title", &s.title))
        .or_else(|| {
            s.content
                .as_deref()
                .and_then(|c| paths("a step's content", c))
        })
        .or_else(|| {
            s.done
                .as_deref()
                .filter(|d| !is_sha(d))
                .map(|d| format!("a step's done \"{d}\" is not a commit"))
        })
}

/// The first fault of the id, as the words after the file's path
fn id_fault(item: &Item, stem: &str) -> Option<String> {
    if !is_id(&item.id) {
        return Some(format!(
            "id \"{}\" is not a name of letters, digits, . _ -",
            item.id
        ));
    }
    if item.id != stem {
        return Some(format!(
            "id \"{}\" is not its file name \"{stem}\"",
            item.id
        ));
    }
    None
}

/// The first fault of the fields serde did not check, after the id and the lane, as the words after the file's path
fn fault(item: &Item) -> Option<String> {
    line("title", &item.title)
        .or_else(|| paths("content", &item.content))
        .or_else(|| item.queued.as_deref().and_then(|q| at("queued", q)))
        .or_else(|| item.retry.as_deref().and_then(|v| line("retry", v)))
        .or_else(|| lines("confirmed", &item.confirmed))
        .or_else(|| lines("waits", &item.waits))
        .or_else(|| needs_fault(&item.needs))
        .or_else(|| {
            item.group
                .as_deref()
                .and_then(|g| ids("group", &[g.to_string()]))
        })
        .or_else(|| item.steps.iter().find_map(step_fault))
        .or_else(|| item.valuable.as_deref().and_then(|v| line("valuable", v)))
        .or_else(|| why_fault("parked", &item.parked))
        .or_else(|| why_fault("cut", &item.cut))
        .or_else(|| item.done.as_ref().and_then(done_fault))
}

fn done_fault(d: &Done) -> Option<String> {
    if d.sha.is_none() && d.version.is_none() {
        return Some("done is not {sha?, version?}, one at least".into());
    }
    let sha = d
        .sha
        .as_deref()
        .filter(|s| !is_sha(s))
        .map(|s| format!("done.sha \"{s}\" is not a commit"));
    sha.or_else(|| {
        d.version
            .as_deref()
            .filter(|v| !is_version(v))
            .map(|v| format!("done.version \"{v}\" is not vN.N.N"))
    })
}

/// The item a file's text gives, or one line naming the first fault, starting with `rel` (the path under dev/queue);
/// the file's folder (`folder`) is the lane and its name the id
pub fn check(text: &str, rel: &str, folder: &str) -> Result<Item, Error> {
    let at = |why: String| Error::Item {
        rel: rel.into(),
        why,
    };
    let mut json: serde_json::Value = serde_json::from_str(text).map_err(|e| at(e.to_string()))?;
    if let Some(o) = json.as_object_mut() {
        o.remove("pinned"); // the old pin (gone since 2026-11-21, VIP is the one mark): read, never kept; a rewrite drops it
    }
    if let Some((key, _)) = json
        .as_object()
        .and_then(|o| o.iter().find(|(_, v)| v.is_null()))
    {
        return Err(at(format!("{key} is null, leave it out"))); // item.ts took a missing field, never a null one
    }
    let item: Item = serde_json::from_value(json).map_err(|e| at(e.to_string()))?;
    let file = rel.rsplit('/').next().unwrap_or(rel);
    let stem = file.strip_suffix(".json").unwrap_or(file);
    if let Some(why) = id_fault(&item, stem) {
        return Err(at(why));
    }
    if item.lane != folder {
        return Err(Error::WrongLane {
            rel: rel.into(),
            lane: item.lane,
            folder: folder.into(),
        });
    }
    match fault(&item) {
        Some(why) => Err(at(why)),
        None => Ok(item),
    }
}

/// The items in dev/queue/`sub` (queued, parked/<folder> ...): each with its .md text ("" when none) and its path; a file
/// that fails its checks, or a folder that cannot be listed, is a line in `bad`. A missing folder is an empty one.
pub fn folder(kept: &mut Kept, queue: &Path, sub: &str) -> Listed<(Item, String, PathBuf)> {
    read_folder(kept, queue, sub, true)
}

/// The same with no .md read: for who wants an item's fields alone (every item of every lane, to tell what a need is)
pub fn fields_in(kept: &mut Kept, queue: &Path, sub: &str) -> Listed<(Item, String, PathBuf)> {
    read_folder(kept, queue, sub, false)
}

fn read_folder(
    kept: &mut Kept,
    queue: &Path,
    sub: &str,
    with_md: bool,
) -> Listed<(Item, String, PathBuf)> {
    let mut out = Listed::default();
    let mut names: Vec<String> = match fs::read_dir(queue.join(sub)) {
        Ok(entries) => entries
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .collect(),
        Err(e) if e.kind() == ErrorKind::NotFound => return out,
        Err(e) => {
            out.bad.push(format!("{sub}: cannot list: {e}"));
            return out;
        }
    };
    names.retain(|n| n.ends_with(".json") && !n.starts_with('.'));
    names.sort();
    let lane = sub.rsplit('/').next().unwrap_or(sub);
    for name in names {
        let path = queue.join(sub).join(&name);
        let Some(text) = kept.read(&path) else {
            if path.exists() {
                out.bad.push(format!("{sub}/{name}: cannot read the file")); // a missing one went since the listing
            }
            continue;
        };
        match check(&text, &format!("{sub}/{name}"), lane) {
            Ok(item) => {
                let md = item
                    .content
                    .first()
                    .filter(|_| with_md)
                    .and_then(|c| kept.read(&queue.join(c)));
                out.rows
                    .push((item, md.unwrap_or_default().trim().to_string(), path));
            }
            Err(why) => out.bad.push(why.to_string()),
        }
    }
    out
}

/// The lines for the header's "N not read": each lane's bad lines under the card's name ("Tools's Parked: ...")
pub(crate) fn unread<T>(card: &str, lanes: &[(&'static str, Listed<T>)]) -> Vec<String> {
    let line = |(key, l): &(&str, Listed<T>)| {
        l.bad
            .iter()
            .map(|b| format!("{}'s {card}: {b}", super::done::name(key)))
            .collect::<Vec<_>>()
    };
    lanes.iter().flat_map(line).collect()
}

/// A title as the queue lists it: its closing full stops off (it was devboard/hooks/reader/text.ts plain)
pub(crate) fn dots_off(title: &str) -> String {
    title.trim_end_matches('.').to_string()
}

/// Whether two titles are the same item's, however their spaces fall and with or without closing full stops
pub(crate) fn same_title(a: &str, b: &str) -> bool {
    let words = |t: &str| dots_off(t).split_whitespace().collect::<Vec<_>>().join(" ");
    words(a) == words(b)
}

/// The titles of the items in dev/queue/`sub`, closing full stops and extra spaces off
pub(crate) fn titles(kept: &mut Kept, queue: &Path, sub: &str) -> Vec<String> {
    folder(kept, queue, sub)
        .rows
        .iter()
        .map(|(item, _, _)| plain(&item.title))
        .collect()
}

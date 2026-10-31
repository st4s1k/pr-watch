// The Waiting card's three rows, read from files (the item "The devboard reads Parked, Later and the Waiting card itself
// in Rust", the read in Rust, part 2): the inbox's items to apply (dev/inbox/*.item), the groom's asks whose item is
// still in a queue or parked folder (state/groom.json) and the docs sweep (state/docsweep.json). A row that cannot be
// read is an Err with its reason, drawn in red and counted in the header. Doctors stays node's until part 3.
use super::holds::iso;
use super::items::{lanes, titles};
use super::when::said;
use super::Kept;
use crate::room::plain;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

/// The docs sweep: how many pages it queued a fix for, and when it looked ("14:41", "yesterday 14:41" ...)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Docs {
    pub queued: usize,
    pub when: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Waiting {
    pub inbox: Result<usize, String>,
    pub groom: Result<Vec<String>, String>,
    pub docs: Result<Option<Docs>, String>,
}

impl Default for Waiting {
    fn default() -> Self {
        Waiting { inbox: Ok(0), groom: Ok(vec![]), docs: Ok(None) }
    }
}

impl Waiting {
    /// The lines for the header's "N not read": each row that failed
    pub fn unread(&self) -> Vec<String> {
        let rows = [("Inbox", self.inbox.as_ref().err()), ("Groom", self.groom.as_ref().err()), ("Docs", self.docs.as_ref().err())];
        rows.into_iter().filter_map(|(name, why)| Some(format!("Waiting's {name}: {why}", why = why?))).collect()
    }
}

/// How many *.item files wait in dev/inbox (a missing folder is none)
fn inbox(tools: &Path) -> Result<usize, String> {
    match fs::read_dir(tools.join("inbox")) {
        Ok(entries) => {
            let names = entries.filter_map(|e| e.ok()?.file_name().into_string().ok());
            Ok(names.filter(|n| n.ends_with(".item") && !n.starts_with('.')).count())
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(0),
        Err(e) => Err(format!("inbox: cannot list: {e}")),
    }
}

/// A state file as JSON: None when it is not there
fn state(kept: &mut Kept, tools: &Path, name: &str) -> Result<Option<Value>, String> {
    let Some(text) = kept.read(&tools.join("state").join(name)) else { return Ok(None) };
    serde_json::from_str(&text).map(Some).map_err(|e| format!("state/{name} does not parse: {e}"))
}

/// The titles of the groom's asks whose item is still queued or parked in any lane (matched by the start of its title)
fn groom(kept: &mut Kept, tools: &Path) -> Result<Vec<String>, String> {
    let Some(json) = state(kept, tools, "groom.json")? else { return Ok(vec![]) };
    if json["at"].as_str().and_then(iso).is_none() {
        return Ok(vec![]); // the groom has not looked (node showed no asks either)
    }
    let queue = tools.join("queue");
    let mut there = vec![];
    for (dir, _) in lanes() {
        there.extend(titles(kept, &queue, dir));
        there.extend(titles(kept, &queue, &format!("parked/{dir}")));
    }
    let asks = json["asks"].as_array().into_iter().flatten().filter_map(|a| a["title"].as_str());
    Ok(asks.filter(|t| !plain(t).is_empty() && there.iter().any(|x| x.starts_with(&plain(t)))).map(String::from).collect())
}

/// The docs sweep: None before the first
fn docs(kept: &mut Kept, tools: &Path) -> Result<Option<Docs>, String> {
    let Some(json) = state(kept, tools, "docsweep.json")? else { return Ok(None) };
    let Some(at) = json["at"].as_str() else { return Ok(None) };
    let Some(at) = iso(at) else { return Err(format!("state/docsweep.json: at \"{at}\" is not a time")) };
    let queued = json["queued"].as_array().map_or(0, Vec::len);
    Ok(Some(Docs { queued, when: said(at, &jiff::Zoned::now()) }))
}

pub fn read(kept: &mut Kept, tools: &Path) -> Waiting {
    Waiting { inbox: inbox(tools), groom: groom(kept, tools), docs: docs(kept, tools) }
}

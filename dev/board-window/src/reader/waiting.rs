// The Waiting card's three rows, read from files (the item "The devboard reads Parked, Later and the Waiting card itself
// in Rust", the read in Rust, part 2): the inbox's items to apply (dev/inbox/*.item), the groom's asks whose item is
// still in a queue or parked folder (state/groom.json) and the docs sweep (state/docsweep.json). A row that cannot be
// read is an Err with its reason, drawn in red and counted in the header. And `needs`, "Needs your answer" (part 3; the
// list /progress prints): the groom's asks, then what is parked and waits on you. The Doctors row comes from watchdog.rs.
use super::groomclock::GroomClock;
use super::holds::iso;
use super::items::{lanes, titles, Listed};
use super::parked::{waits_on_you, ParkedRow};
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

/// A question the groom asks: its list ("tools" or "waiting"), the title of the item and why
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Ask {
    pub list: String,
    pub title: String,
    pub why: String,
}

/// One line of "Needs your answer": a groom's ask or a parked item, its lane (an ask's is its list), title and why
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Need {
    pub ask: bool,
    pub lane: String,
    pub title: String,
    pub why: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Waiting {
    pub inbox: Result<usize, String>,
    pub groom: Result<Vec<Ask>, String>,
    pub needs: Result<Vec<Need>, String>,
    pub docs: Result<Option<Docs>, String>,
    /// The Groom row's clock and its Run button's state (groomclock.rs); read apart, with the tmux panes
    #[serde(default)]
    pub clock: GroomClock,
}

impl Default for Waiting {
    fn default() -> Self {
        Waiting { inbox: Ok(0), groom: Ok(vec![]), needs: Ok(vec![]), docs: Ok(None), clock: GroomClock::default() }
    }
}

impl Waiting {
    /// The lines for the header's "N not read": each row that failed
    pub fn unread(&self) -> Vec<String> {
        let rows = [
            ("Inbox", self.inbox.as_ref().err()),
            ("Groom", self.groom.as_ref().err()),
            ("Needs", self.needs.as_ref().err()),
            ("Docs", self.docs.as_ref().err()),
        ];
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

/// The groom's asks whose item is still queued, parked or in later in any lane (matched by the start of its title)
fn groom(kept: &mut Kept, tools: &Path) -> Result<Vec<Ask>, String> {
    let Some(json) = state(kept, tools, "groom.json")? else { return Ok(vec![]) };
    if json["at"].as_str().and_then(iso).is_none() {
        return Ok(vec![]); // the groom has not looked (node showed no asks either)
    }
    let queue = tools.join("queue");
    let mut there = vec![];
    for (dir, _) in lanes() {
        there.extend(titles(kept, &queue, dir));
        there.extend(titles(kept, &queue, &format!("parked/{dir}")));
        there.extend(titles(kept, &queue, &format!("later/{dir}")));
    }
    let text = |a: &Value, key: &str| a[key].as_str().unwrap_or("").to_string();
    let asks = json["asks"].as_array().into_iter().flatten().filter(|a| a["title"].is_string());
    let asks = asks.map(|a| Ask { list: text(a, "list"), title: text(a, "title"), why: text(a, "why") });
    Ok(asks.filter(|a| !plain(&a.title).is_empty() && there.iter().any(|x| x.starts_with(&plain(&a.title)))).collect())
}

/// "Needs your answer": the groom's asks first, then each lane's parked rows (the lanes' order, newest first) that wait on
/// you: not a cut item, not one the groom asks about (listed once, as its ask), not one that waits for the switch or for
/// another item. A groom that could not be read makes it unreadable, with the same words
fn needs(groom: &Result<Vec<Ask>, String>, parked: &[(&str, Listed<ParkedRow>)]) -> Result<Vec<Need>, String> {
    let asks = groom.as_ref().map_err(Clone::clone)?;
    let mut out: Vec<Need> = asks.iter().map(|a| Need { ask: true, lane: a.list.clone(), title: a.title.clone(), why: a.why.clone() }).collect();
    for (lane, listed) in parked {
        let list = if *lane == "tools" { "tools" } else { "waiting" };
        let asked = |row: &ParkedRow| asks.iter().any(|a| a.list == list && !plain(&a.title).is_empty() && plain(&row.title).starts_with(&plain(&a.title)));
        for row in listed.rows.iter().filter(|r| !r.why.starts_with("cut:") && waits_on_you(&r.why) && !asked(r)) {
            out.push(Need { ask: false, lane: (*lane).to_string(), title: row.title.clone(), why: row.why.clone() });
        }
    }
    Ok(out)
}

/// The docs sweep: None before the first
fn docs(kept: &mut Kept, tools: &Path, now: &jiff::Zoned) -> Result<Option<Docs>, String> {
    let Some(json) = state(kept, tools, "docsweep.json")? else { return Ok(None) };
    let Some(at) = json["at"].as_str() else { return Ok(None) };
    let Some(at) = iso(at) else { return Err(format!("state/docsweep.json: at \"{at}\" is not a time")) };
    let queued = json["queued"].as_array().map_or(0, Vec::len);
    Ok(Some(Docs { queued, when: said(at, now) }))
}

/// The Waiting card's rows; `parked` is every lane's Parked rows (parked::read)
pub fn read(kept: &mut Kept, tools: &Path, parked: &[(&str, Listed<ParkedRow>)]) -> Waiting {
    read_at(kept, tools, parked, &jiff::Zoned::now())
}

/// The same as of `now`
pub fn read_at(kept: &mut Kept, tools: &Path, parked: &[(&str, Listed<ParkedRow>)], now: &jiff::Zoned) -> Waiting {
    let groom = groom(kept, tools);
    Waiting { inbox: inbox(tools), needs: needs(&groom, parked), groom, docs: docs(kept, tools, now), clock: GroomClock::default() }
}

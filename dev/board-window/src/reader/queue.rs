// The Queue of the Features, Bugs, Tests and Rust lanes, read from the item files (the read in Rust, part 6): the items of a
// lane's folder in the order its runner picks them (order.rs), the one being built first and marked, the VIP marks right after
// it, what each waits for, its spec when the file is there, and what each is expected to cost and take (buildcosts.rs). A
// file that fails its checks is a red line under the rows, counted in the header; an item with no estimate says so, never
// "about 0 min". Twin of devboard/hooks/reader/queue.ts, which /progress and the runner's gate still use. The Tools lane's
// rows are node's until part 8: from_node takes them.
use super::buildcosts::{price, Built};
use super::holds::{PAUSE_ROWS, RUNNERS};
use super::items::{self, dots_off, same_title, Item, Kind, Listed, Size};
use super::order;
use super::runner::Runner;
use super::Kept;
use jiff::Timestamp;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

static SPEC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bSpecs?:\s+(specs/[\w.-]+\.md)\b").expect("a fixed pattern"));

/// One row of a lane's Queue: its place, its item, what it waits for, and what its build is expected to cost and take
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct QueueRow {
    /// Its place in the list as the runner picks it (the VIP marks do not change it), from 1
    pub n: usize,
    pub id: String,
    pub title: String,
    pub size: Option<Size>,
    pub kind: Option<Kind>,
    /// The runner builds it now
    pub building: bool,
    /// Marked VIP: it builds first, past the automatic waits
    pub vip: bool,
    /// "waits for <title>" while an item it needs is not done
    pub waits: String,
    /// The ids of the items it needs and are not done
    pub after: Vec<String>,
    /// The spec its text names, its full path, when the file is there
    pub spec: String,
    pub md: String,
    /// What its build is expected to cost, M units; none with no build to go by
    pub cost: Option<f64>,
    /// The same in % of the 5-hour window, to a tenth
    pub window_pct: Option<f64>,
    /// How long its build is expected to take, minutes
    pub minutes: Option<f64>,
    /// The item being built: what its session spent so far, M units
    pub spent: Option<f64>,
    /// The item being built: how long since its build started, minutes
    pub ran: Option<u64>,
}

impl QueueRow {
    /// What the row says of its build: "Its build takes about 26 min and about 0.9 % of the 5-hour window.", either part
    /// alone when only one is known, or that there is no build to go by
    pub fn takes(&self) -> String {
        let min = self.minutes.map(|m| format!("about {}\u{a0}min", m.round()));
        let pct = self.window_pct.map(|p| if p < 0.1 { "under 0.1\u{a0}%".to_string() } else { format!("about {p:.1}\u{a0}%") });
        match (min, pct) {
            (Some(m), Some(p)) => format!("Its build takes {m} and {p} of the 5-hour window."),
            (Some(m), None) => format!("Its build takes {m}."),
            (None, Some(p)) => format!("Its build takes {p} of the 5-hour window."),
            (None, None) => "No build to go by yet.".into(),
        }
    }
}

/// What the prices of the rows come from: the builds that finished, each runner's usual build (minutes, by lane key), the
/// 5-hour window's unit (M units in 1 %) and how long the tools runner's build session has run (none while none runs)
pub struct Prices<'a> {
    pub built: &'a [Built],
    pub usual: &'a [(&'static str, Option<f64>)],
    pub unit: Option<f64>,
    pub tools_ran: Option<u64>,
}

/// Where an item is: in the queue, parked, later or done
#[derive(Clone, Copy, PartialEq)]
enum At {
    Queued,
    Parked,
    Later,
    Done,
}

/// Every item by id, in any lane and any state: its title and where it is. A done one wins
type Known = HashMap<String, (String, At)>;

/// The items of the five lanes' folders (queued, parked, later, done), their fields only
fn known(kept: &mut Kept, queue: &Path) -> Known {
    let mut all = Known::new();
    for (id, _) in &PAUSE_ROWS[..RUNNERS] {
        for (dir, at) in [("", At::Queued), ("parked/", At::Parked), ("later/", At::Later), ("done/", At::Done)] {
            for (item, _, _) in items::fields_in(kept, queue, &format!("{dir}{id}")).rows {
                if all.get(&item.id).is_none_or(|(_, was)| *was != At::Done) {
                    all.insert(item.id, (item.title, at));
                }
            }
        }
    }
    all
}

/// "waits for <title>": a need in the queue or parked says its title, one in later or in no folder "<title or id>: not in the
/// queue"; the parts joined by " · "
fn wait_words(ids: &[String], known: &Known) -> String {
    let part = |id: &String| match known.get(id) {
        Some((title, At::Queued | At::Parked)) => title.clone(),
        Some((title, _)) => format!("{title}: not in the queue"),
        None => format!("{id}: not in the queue"),
    };
    format!("waits for {}", ids.iter().map(part).collect::<Vec<_>>().join(" · "))
}

/// A row of an item: its fields, its text and the spec its text names when that file is there
fn row(item: &Item, md: &str, tools: &Path, n: usize) -> QueueRow {
    let spec = SPEC.captures(md).map(|c| tools.join(&c[1])).filter(|p| p.is_file());
    QueueRow {
        n,
        id: item.id.clone(),
        title: dots_off(&item.title),
        size: Some(item.size),
        kind: Some(item.kind),
        md: md.to_string(),
        spec: spec.map_or(String::new(), |p| p.display().to_string()),
        ..QueueRow::default()
    }
}

/// The titles a lane's VIP marks hold, in the order marked (state/vip-<lane id>.json; the state name before the move to ids)
fn vip_titles(kept: &mut Kept, state: &Path, moved: bool, (id, name): (&str, &str)) -> Vec<String> {
    let marks = kept.json(&state.join(format!("vip-{}.json", if moved { id } else { name })));
    let titles = marks.as_ref().and_then(Value::as_array).into_iter().flatten();
    titles.filter_map(|m| m["title"].as_str()).filter(|t| !t.is_empty()).map(String::from).collect()
}

/// The rows with the VIP-marked ones moved up to the first places after the one being built, in the order marked; a title
/// that is not in the list changes nothing
fn with_vips(rows: Vec<QueueRow>, titles: &[String]) -> Vec<QueueRow> {
    let mut marked: Vec<usize> = vec![];
    for title in titles {
        let at = rows.iter().position(|r| !r.building && dots_off(&r.title) == dots_off(title));
        marked.extend(at.filter(|i| !marked.contains(i)));
    }
    if marked.is_empty() {
        return rows;
    }
    let vips = marked.iter().map(|i| QueueRow { vip: true, ..rows[*i].clone() });
    let rest = rows.iter().enumerate().filter(|(i, r)| !r.building && !marked.contains(i)).map(|(_, r)| r.clone());
    rows.iter().filter(|r| r.building).cloned().chain(vips).chain(rest).collect()
}

/// The lane's item being built, as a row: from its file in the lane's folder, else in done/ (it may have moved there already);
/// none when no file has it
fn building_row(kept: &mut Kept, queue: &Path, tools: &Path, id: &str, title: &str, found: &[(Item, String)]) -> Option<QueueRow> {
    let own = found.iter().find(|(i, _)| same_title(&i.title, title)).map(|(i, md)| (i.clone(), md.clone()));
    let (item, md) = own.or_else(|| {
        let done = items::fields_in(kept, queue, &format!("done/{id}")); // a done folder is long: only the one item's text is read
        let item = done.rows.into_iter().map(|(i, _, _)| i).find(|i| same_title(&i.title, title))?;
        let md = item.content.first().and_then(|c| kept.read(&queue.join(c))).unwrap_or_default();
        Some((item, md.trim().to_string()))
    })?;
    Some(QueueRow { building: true, ..row(&item, &md, tools, 1) })
}

/// One lane's Queue (`ids`: its folder and its state name): the item being built first, then its folder's items in the
/// runner's order, the VIP-marked ones right after the first
fn lane(kept: &mut Kept, tools: &Path, known_of: &mut Option<Known>, ids: (&str, &str), building: Option<&str>, now: Timestamp) -> Listed<QueueRow> {
    let (queue, state) = (tools.join("queue"), tools.join("state"));
    let mut out = items::folder(kept, &queue, ids.0);
    let found: Vec<(Item, String)> = std::mem::take(&mut out.rows).into_iter().map(|(i, md, _)| (i, md)).collect();
    let mut rows: Vec<QueueRow> = vec![];
    if let Some(title) = building {
        rows.push(building_row(kept, &queue, tools, ids.0, title, &found).unwrap_or_else(|| {
            out.bad.push(format!("{0}: the item being built, \"{1}\", has no item file in {0}/ or done/{0}/", ids.0, dots_off(title)));
            QueueRow { n: 1, title: dots_off(title), building: true, ..QueueRow::default() }
        }));
    }
    if known_of.is_none() && found.iter().any(|(i, _)| !i.needs.is_empty()) {
        *known_of = Some(known(kept, &queue)); // a lane with no needs reads nothing more
    }
    let plain: Vec<Item> = found.iter().map(|(i, _)| i.clone()).collect();
    for i in order::order(&plain, order::turn(kept, &state, ids.0, ids.1), now) {
        let (item, md) = &found[i];
        if building.is_some_and(|b| same_title(&item.title, b)) {
            continue;
        }
        let mut r = row(item, md, tools, rows.len() + 1);
        if let Some(known) = known_of.as_ref() {
            let unmet: Vec<String> = item.needs.iter().filter(|id| known.get(*id).is_none_or(|(_, at)| *at != At::Done)).cloned().collect();
            if !unmet.is_empty() {
                (r.waits, r.after) = (wait_words(&unmet, known), unmet);
            }
        }
        rows.push(r);
    }
    let moved = kept.read(&state.join(".lane-ids")).is_some();
    Listed { rows: with_vips(rows, &vip_titles(kept, &state, moved, ids)), bad: out.bad }
}

/// A row of node's Tools queue, or why it does not read
fn node_row(v: &Value) -> Result<QueueRow, String> {
    let text = |key: &str| v[key].as_str().unwrap_or("").to_string();
    let title = Some(text("title")).filter(|t| !t.is_empty()).ok_or("it has no title")?;
    let word = |key: &str| Some(text(key)).filter(|w| !w.is_empty()).map(Value::from);
    let size = word("size").map(|w| serde_json::from_value(w.clone()).map_err(|_| format!("size {w} is not S, M, L or XL")));
    let kind = word("kind").map(|w| serde_json::from_value(w.clone()).map_err(|_| format!("kind {w} is not a kind")));
    let after = v["after"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
    Ok(QueueRow {
        n: v["n"].as_u64().map_or(0, |n| n as usize),
        id: text("id"),
        title,
        size: size.transpose()?,
        kind: kind.transpose()?,
        building: v["building"] == json!(true),
        vip: v["vip"] == json!(true),
        waits: text("waits"),
        after,
        spec: text("spec"),
        md: text("md"),
        cost: v["cost"].as_f64(),
        window_pct: v["window_pct"].as_f64(),
        minutes: v["minutes"].as_f64(),
        spent: v["spent"].as_f64(),
        ran: v["ran"].as_u64(),
    })
}

/// The Tools lane's rows as node makes them (tools.queue.next), until part 8 reads them here; a row that does not parse is a
/// red line
pub fn from_node(rows: Option<&Value>) -> Listed<QueueRow> {
    let mut out = Listed::default();
    for (i, v) in rows.and_then(Value::as_array).into_iter().flatten().enumerate() {
        match node_row(v) {
            Ok(r) => out.rows.push(r),
            Err(why) => out.bad.push(format!("tools/queue/next[{i}]: {why}")),
        }
    }
    out
}

/// Every lane's Queue, keyed as the read keys its lanes (queue, bugs, testfix, tools, rust). `runners` tell which item each
/// runner builds; `tools_rows` are the Tools lane's, made by from_node, priced here as the others (node no longer makes the
/// share of the window, the minutes nor the time built)
pub fn read(kept: &mut Kept, tools: &Path, runners: &[(&'static str, Result<Runner, String>)], tools_rows: Listed<QueueRow>, prices: &Prices, now: Timestamp) -> Vec<(&'static str, Listed<QueueRow>)> {
    let mut known_of = None;
    let mut out = vec![];
    for (id, name) in &PAUSE_ROWS[..RUNNERS] {
        let usual = prices.usual.iter().find(|(key, _)| key == name).and_then(|(_, m)| *m);
        let listed = if *name == "tools" {
            let mut rows = tools_rows.rows.clone();
            price(&mut rows, prices.built, usual, prices.unit, None);
            rows.iter_mut().filter(|r| r.building).for_each(|r| r.ran = prices.tools_ran);
            Listed { rows, bad: tools_rows.bad.clone() }
        } else {
            let runner = runners.iter().find(|(key, _)| key == name).and_then(|(_, r)| r.as_ref().ok());
            let building = runner.and_then(|r| r.building.as_ref());
            let mut listed = lane(kept, tools, &mut known_of, (id, name), building.map(|b| b.item.as_str()), now);
            price(&mut listed.rows, prices.built, usual, prices.unit, building);
            listed
        };
        out.push((*name, listed));
    }
    out
}

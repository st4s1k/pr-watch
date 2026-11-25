// The Queue of the Features, Bugs, Tests and Refactor lanes, read from the item files (the read in Rust, part 6): the items of a
// lane's folder in the order its runner picks them (order.rs), the one being built first and marked, the VIP marks right after
// it, what each waits for, its spec when the file is there, and what each is expected to cost and take (buildcosts.rs). A
// file that fails its checks is a red line under the rows, counted in the header; an item with no estimate says so, never
// "about 0 min". The Tools lane's rows are read the same way (part 8): the item in flight first and marked while it is built
// or checked, with what its build session spent so far, out of the queue once it waits to merge or go live (tools.rs reads
// its record).
use super::buildcosts::{price, Built};
use super::holds::{PAUSE_ROWS, RUNNERS};
use super::items::{self, dots_off, same_title, Item, Kind, Listed, Size};
use super::order::Order;
use super::parked::waits_on_you;
use super::parts::{self, Parts};
use super::partsrow::{self, PartsRow, Where};
use super::runner::Runner;
use super::shipping::StageState;
use super::stages::StageName;
use super::tools::Record;
use super::vipneeds::{self, Lift, Lifter};
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::control::builder::LaneBuilder;
use crate::queue::pictures::{drawn, Waits};
use crate::Error;
use jiff::Timestamp;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

static SPEC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bSpecs?:\s+(specs/[\w.-]+\.md)\b").expect("a fixed pattern"));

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
    /// Lifted, not marked: the marked item that needs it (a marked row has none)
    pub lifted_by: Option<Lifter>,
    /// "waits for <title>" while an item it needs is not done
    pub waits: String,
    /// The same on one short line for a header: the first need's head, its lane when it is another's, "+N more"
    pub waits_short: String,
    /// The ids of the items it needs and are not done
    pub after: Vec<String>,
    /// Those of `after` that are parked
    pub after_parked: Vec<String>,
    /// The spec its text names, its full path, when the file is there
    pub spec: String,
    /// The missing pictures its wait record names (`state/picture-waits.json`)
    pub picture: Vec<String>,
    /// Every missing picture in its wait record is a file again, waiting for Yes
    pub drawn: bool,
    /// The mockup session did not start when the missing picture was found
    pub no_agent: bool,
    pub md: String,
    pub part: String,
    /// Its Parts row (and list) when the item is built in parts (partsrow::queued)
    pub parts: Option<PartsRow>,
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
    /// What a row with a missing picture says it waits for (the one place of these words): empty when no picture is missing
    pub fn picture_words(&self) -> &'static str {
        match (self.picture.is_empty(), self.no_agent) {
            (true, _) => "",
            (false, true) => "needs a picture, start the mockup agent",
            (false, false) => "needs a picture",
        }
    }

    /// What the row says of its build: "Its build takes about 26 min and about 0.9 % of the 5-hour window.", either part
    /// alone when only one is known, or that there is no build to go by
    pub fn takes(&self) -> String {
        let min = self
            .minutes
            .map(|m| format!("about {}\u{a0}min", m.round()));
        let pct = self.window_pct.map(|p| {
            if p < 0.1 {
                "under 0.1\u{a0}%".to_string()
            } else {
                format!("about {p:.1}\u{a0}%")
            }
        });
        match (min, pct) {
            (Some(m), Some(p)) => format!("Its build takes {m} and {p} of the 5-hour window."),
            (Some(m), None) => format!("Its build takes {m}."),
            (None, Some(p)) => format!("Its build takes {p} of the 5-hour window."),
            (None, None) => "No build to go by yet.".into(),
        }
    }

    // A queue row that waits for another item (the maintainer, 2026-10-30: it sorts after that item; 2026-11-02: it says
    // "after <item>" as a grey note after its title, and keeps its place number). The runner skips such a row until its needs are done (`LaneQueue::buildable` in loops/lanequeue.rs), so the
    // list is shown in the order the rows can build.
    /// The queue in the order its items can build: an item that waits for another one of this queue comes right after it;
    /// the rest (no need, or a need in another lane) stay as they stood
    pub fn by_needs(mut left: Vec<&QueueRow>) -> Vec<&QueueRow> {
        let mut out: Vec<&QueueRow> = vec![];
        while !left.is_empty() {
            let ready = |x: &&QueueRow| !x.after.iter().any(|n| left.iter().any(|o| o.id == *n));
            let at = left.iter().position(ready).unwrap_or(0); // a loop of needs: as it stood
            out.push(left.remove(at));
        }
        out
    }

    /// What the row says after its title while it waits: "after <item>", the item furthest down `next` that it waits for
    /// (the last of its needs when none is in `next`); nothing when it waits for none
    pub fn after_note(&self, next: &[&QueueRow]) -> String {
        let furthest = self
            .after
            .iter()
            .max_by_key(|n| next.iter().position(|o| o.id == **n));
        furthest.map_or(String::new(), |need| {
            format!(
                "after {need}{}",
                if self.after_parked.contains(need) {
                    " (parked)"
                } else {
                    ""
                }
            )
        })
    }

    /// The item the note's "after" names: the same one `after_note` says
    pub fn after_need(&self, next: &[&QueueRow]) -> String {
        self.after
            .iter()
            .max_by_key(|n| next.iter().position(|o| o.id == **n))
            .cloned()
            .unwrap_or_default()
    }
}

/// What the prices of the rows come from: the builds that finished, each runner's usual build (minutes, by lane key), the
/// 5-hour window's unit (M units in 1 %), how long the tools runner's build session has run (none while none runs) and what
/// that session cost so far, M units (none when it is not known)
pub struct Prices<'a> {
    pub built: &'a [Built],
    pub usual: &'a [(&'static str, Option<f64>)],
    pub unit: Option<f64>,
    pub tools_ran: Option<u64>,
    pub tools_spent: Option<f64>,
}

/// Where an item is: in the queue, parked, later or done
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum At {
    Queued,
    Parked,
    Later,
    Done,
}

/// Every item by id, in any lane and any state: its fields and where it is. A done one wins
pub(crate) type Known = HashMap<String, (Item, At)>;

/// The items of the five lanes' folders (queued, parked, later, done), their fields only
pub(crate) fn known(kept: &mut Kept, queue: &Path) -> Known {
    let mut all = Known::new();
    for (id, _) in &PAUSE_ROWS[..RUNNERS] {
        for (dir, at) in [
            ("", At::Queued),
            ("parked/", At::Parked),
            ("later/", At::Later),
            ("done/", At::Done),
        ] {
            for (item, _, _) in items::fields_in(kept, queue, &format!("{dir}{id}")).rows {
                if all.get(&item.id).is_none_or(|(_, was)| *was != At::Done) {
                    all.insert(item.id.clone(), (item, at));
                }
            }
        }
    }
    all
}

/// The item that really blocks a need: down the chain of needs of queued items to the first that is not queued (parked, later,
/// in no folder) or has no open need left. It stops at an item it has seen
fn blocker<'a>(id: &'a str, known: &'a Known) -> &'a str {
    let (mut cur, mut seen) = (id, vec![id]);
    while let Some((item, At::Queued)) = known.get(cur) {
        let open = item
            .needs
            .iter()
            .map(|n| parts::need_of(n).0)
            .find(|n| !matches!(known.get(*n), Some((_, At::Done))));
        match open {
            Some(next) if !seen.contains(&next) => {
                seen.push(next);
                cur = next;
            }
            _ => break,
        }
    }
    cur
}

/// What a row waits for, in full and short (`lane`: the row's own). Full: "waits for <title>" of the item that really blocks
/// (`blocker`); "waits for your answer on <title>" when that one is parked and waits on you; "<title> (parked)" when parked for
/// another reason; one in later or in no folder "<title or id>: not in the queue"; a part need says its part ("<head>, part 5
/// of 8"); the parts joined by " · ". Short: the first need's head ("Guard tests hold the code's shape"), its lane in brackets
/// when it is another lane's, then "+N more". `text_of`: a queued, parked or later item's text by id
fn wait_words(
    needs: &[String],
    known: &Known,
    lane: &str,
    mut text_of: impl FnMut(&str) -> Option<String>,
) -> (String, String) {
    let mut part = |need: &String| {
        let (own, n) = parts::need_of(need);
        let id = blocker(own, known);
        let Some((item, at)) = known.get(id) else {
            let said = format!("{need}: not in the queue");
            return (said.clone(), said, false);
        };
        let n = n.filter(|_| id == own);
        let (title, head) = match n {
            Some(n) => {
                let total =
                    parts::total_of_item(item.content.len(), &text_of(id).unwrap_or_default());
                let part = |head: &str| parts::part_title(head, n, total, "");
                (
                    part(&parts::head_of(&item.title)),
                    part(&parts::short_head(&item.title)),
                )
            }
            None => (item.title.clone(), parts::short_head(&item.title)),
        };
        let other = if item.lane == lane {
            String::new()
        } else {
            format!(" ({})", item.lane)
        };
        let yours = *at == At::Parked && item.parked.as_ref().is_some_and(|p| waits_on_you(&p.why));
        let tail = match at {
            At::Parked if !yours => " (parked)",
            At::Queued | At::Parked => "",
            _ => ": not in the queue",
        };
        (
            format!("{title}{tail}"),
            format!("{head}{other}{tail}"),
            yours,
        )
    };
    let all: Vec<(String, String, bool)> = needs.iter().map(&mut part).collect();
    let full = all
        .iter()
        .map(|(f, _, _)| f.as_str())
        .collect::<Vec<_>>()
        .join(" · ");
    let more = if all.len() > 1 {
        format!(" +{} more", all.len() - 1)
    } else {
        String::new()
    };
    let verb = if all.first().is_some_and(|(_, _, y)| *y) {
        "waits for your answer on"
    } else {
        "waits for"
    };
    (
        format!("{verb} {full}"),
        format!("{verb} {}{more}", all.first().map_or("", |(_, s, _)| s)),
    )
}

/// An item's text, the first of its files, when it is not done (a done item's needs are met whole)
pub(crate) fn text_in(kept: &mut Kept, queue: &Path, known: &Known, id: &str) -> Option<String> {
    let (item, _) = known.get(id).filter(|(_, at)| *at != At::Done)?;
    kept.read(&queue.join(item.content.first()?))
}

/// A row of an item: its fields, its text and the spec its text names when that file is there
fn row(item: &Item, md: &str, tools: &Path, n: usize) -> QueueRow {
    let spec = SPEC
        .captures(md)
        .map(|c| tools.join(&c[1]))
        .filter(|p| p.is_file());
    QueueRow {
        n,
        id: item.id.clone(),
        title: dots_off(&item.title),
        size: Some(item.size),
        kind: Some(item.kind.clone()),
        md: md.to_string(),
        spec: spec.map_or(String::new(), |p| p.display().to_string()),
        ..QueueRow::default()
    }
}

/// The titles a lane's VIP marks hold, in the order marked (state/vip-<lane id>.json; the state name before the move to ids)
pub(super) fn vip_titles(
    kept: &mut Kept,
    state: &Path,
    moved: bool,
    (id, name): (&str, &str),
) -> Vec<String> {
    let marks = kept.json(&state.join(format!("vip-{}.json", if moved { id } else { name })));
    let titles = marks
        .as_ref()
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    titles
        .filter_map(|m| m["title"].as_str())
        .filter(|t| !t.is_empty())
        .map(String::from)
        .collect()
}

/// The rows with the VIP ones (`vip`: the ids the marks lift, needs first, vipneeds.rs) moved up to the first places after the
/// one being built, in that order; the one being built stays first and is flagged when its id is lifted; an id that is not in
/// the list changes nothing
fn with_vips(rows: Vec<QueueRow>, vip: &[Lift]) -> Vec<QueueRow> {
    let lift = |id: &str| vip.iter().find(|l| l.id == id);
    let marked: Vec<usize> = vip
        .iter()
        .filter_map(|l| rows.iter().position(|r| !r.building && r.id == l.id))
        .collect();
    let building = rows.iter().filter(|r| r.building).map(|r| QueueRow {
        vip: lift(&r.id).is_some(),
        lifted_by: lift(&r.id).and_then(|l| l.by.clone()),
        ..r.clone()
    });
    let vips = marked.iter().map(|i| QueueRow {
        vip: true,
        lifted_by: lift(&rows[*i].id).and_then(|l| l.by.clone()),
        ..rows[*i].clone()
    });
    let rest = rows
        .iter()
        .enumerate()
        .filter(|(i, r)| !r.building && !marked.contains(i))
        .map(|(_, r)| r.clone());
    building.chain(vips).chain(rest).collect()
}

/// The lane's item being built, as a row: from its file in the lane's folder, else in done/ (it may have moved there already);
/// none when no file has it
fn building_row(
    kept: &mut Kept,
    queue: &Path,
    tools: &Path,
    id: &str,
    title: &str,
    found: &[(Item, String)],
) -> Option<QueueRow> {
    let own = found
        .iter()
        .find(|(i, _)| same_title(&i.title, title))
        .map(|(i, md)| (i.clone(), md.clone()));
    let (item, md) = own.or_else(|| {
        let done = items::fields_in(kept, queue, &format!("done/{id}")); // a done folder is long: only the one item's text is read
        let item = done
            .rows
            .into_iter()
            .map(|(i, _, _)| i)
            .find(|i| same_title(&i.title, title))?;
        let md = item
            .content
            .first()
            .and_then(|c| kept.read(&queue.join(c)))
            .unwrap_or_default();
        Some((item, md.trim().to_string()))
    })?;
    Some(QueueRow {
        building: true,
        ..row(&item, &md, tools, 1)
    })
}

/// One lane's Queue (`ids`: its folder and its state name): the item being built first, then its folder's items in the
/// runner's order, the VIP-marked ones right after the first; `out`: an item that is no queue item any more (it waits to merge
/// or go live)
fn lane(
    kept: &mut Kept,
    tools: &Path,
    known_of: &mut Option<Known>,
    ids: (&str, &str),
    (building, out): (Option<&str>, &[&str]),
    vip: &[Lift],
    now: Timestamp,
) -> Listed<QueueRow> {
    let (queue, state) = (
        DevHome::of(&tools).join("queue"),
        DevHome::of(&tools).join("state"),
    );
    let mut listed = items::folder(kept, &queue, ids.0);
    let found: Vec<(Item, String)> = std::mem::take(&mut listed.rows)
        .into_iter()
        .map(|(i, md, _)| (i, md))
        .collect();
    let mut rows: Vec<QueueRow> = vec![];
    if let Some(title) = building {
        rows.push(
            building_row(kept, &queue, tools, ids.0, title, &found).unwrap_or_else(|| {
                listed.bad.push(format!(
                    "{0}: the item being built, \"{1}\", has no item file in {0}/ or done/{0}/",
                    ids.0,
                    dots_off(title)
                ));
                QueueRow {
                    n: 1,
                    title: dots_off(title),
                    building: true,
                    ..QueueRow::default()
                }
            }),
        );
    }
    if known_of.is_none() && found.iter().any(|(i, _)| !i.needs.is_empty()) {
        *known_of = Some(known(kept, &queue)); // a lane with no needs reads nothing more
    }
    let plain: Vec<Item> = found.iter().map(|(i, _)| i.clone()).collect();
    let order = Order {
        items: &plain,
        turn: Order::saved_turn(kept, &state, ids.0, ids.1),
        now,
    };
    let pic_waits = Waits::read(&state);
    let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    for i in order.picks() {
        let (item, md) = &found[i];
        if building
            .iter()
            .chain(out)
            .any(|t| same_title(&item.title, t))
        {
            continue;
        }
        let mut r = row(item, md, tools, rows.len() + 1);
        r.parts = partsrow::queued(
            kept,
            &Where {
                repo: &tools.join(".."),
                plans: &state.join("plans"),
                lane: ids.0,
            },
            &item.id,
            md,
            &item.title,
            now,
        );
        if let Some(known) = known_of.as_ref() {
            let done = |id: &str| known.get(id).is_some_and(|(_, at)| *at == At::Done);
            let unmet = parts::unmet(&item.needs, done, |id| text_in(kept, &queue, known, id));
            if !unmet.is_empty() {
                let mut after: Vec<String> = vec![];
                for need in &unmet {
                    let id = parts::need_of(need).0.to_string();
                    if !after.contains(&id) {
                        after.push(id);
                    }
                }
                r.after_parked = after
                    .iter()
                    .filter(|a| matches!(known.get(*a), Some((_, At::Parked))))
                    .cloned()
                    .collect();
                ((r.waits, r.waits_short), r.after) = (
                    wait_words(&unmet, known, ids.0, |id| text_in(kept, &queue, known, id)),
                    after,
                );
            }
        }
        if let Some(w) = pic_waits.get(&item.id) {
            r.picture = w.missing.clone();
            r.drawn = drawn(w, &home);
            r.no_agent = !w.agent;
            if r.waits.is_empty() {
                r.waits = r.picture_words().to_string();
            }
        }
        rows.push(r);
    }
    Listed {
        rows: with_vips(rows, vip),
        bad: listed.bad,
    }
}

/// Every lane's Queue, keyed as the read keys its lanes (queue, bugs, testfix, tools, refactor). `runners` tell which item each
/// runner builds, and `record` the item the tools runner has in flight (a record that cannot be read leaves the Tools queue as
/// its folder has it: the lane's In flight says why)
pub fn read(
    kept: &mut Kept,
    tools: &Path,
    runners: &[(&'static str, Result<Runner, Error>)],
    record: &Result<Option<Record>, Error>,
    prices: &Prices,
    now: Timestamp,
) -> Vec<(&'static str, Listed<QueueRow>)> {
    let mut known_of = None;
    let mut out = vec![];
    let vip = vipneeds::lift(kept, tools);
    for (id, name) in &PAUSE_ROWS[..RUNNERS] {
        let usual = prices
            .usual
            .iter()
            .find(|(key, _)| key == name)
            .and_then(|(_, m)| *m);
        let listed = if *name == "tools" {
            let (building, out) = match record {
                Ok(Some(r)) if matches!(r.stage, StageName::Build | StageName::Check) => {
                    (Some(r.item.as_str()), vec![])
                }
                Ok(Some(r)) => (None, vec![r.item.as_str()]),
                _ => (None, vec![]),
            };
            let mut listed = lane(
                kept,
                tools,
                &mut known_of,
                (id, name),
                (building, &out),
                &vip,
                now,
            );
            price(&mut listed.rows, prices.built, usual, prices.unit, None);
            // what its item spent: its build session's cost so far; in its check, with no session, all of its cost
            let in_check = prices.tools_ran.is_none()
                && matches!(record, Ok(Some(r)) if r.stage == StageName::Check);
            for r in listed.rows.iter_mut().filter(|r| r.building) {
                r.ran = prices.tools_ran;
                r.spent = if in_check {
                    r.cost
                } else {
                    r.cost.map(|_| prices.tools_spent.unwrap_or(0.0))
                };
            }
            listed
        } else {
            let runner = runners
                .iter()
                .find(|(key, _)| key == name)
                .and_then(|(_, r)| r.as_ref().ok());
            let building = runner.and_then(|r| r.building.as_ref());
            // the items of builders 2..n leave the lane's list: each one's own part shows it
            let others: Vec<&str> = runners
                .iter()
                .filter(|(key, _)| LaneBuilder::of_key(key).is_some_and(|b| b.row.1 == *name))
                .filter_map(|(_, r)| Some(r.as_ref().ok()?.building.as_ref()?.item.as_str()))
                .collect();
            let mut listed = lane(
                kept,
                tools,
                &mut known_of,
                (id, name),
                (building.map(|b| b.item.as_str()), &others),
                &vip,
                now,
            );
            // an item whose part is in its check: In flight says that part, so its row says none
            let in_check = runner
                .and_then(|r| r.ship.as_ref())
                .filter(|s| !s.parked && s.push != StageState::Done);
            for r in listed
                .rows
                .iter_mut()
                .filter(|r| in_check.is_some_and(|s| same_title(&r.title, &s.title)))
            {
                r.parts = None;
            }
            let head = in_check
                .and_then(|s| parts::part_said(&s.title))
                .map(|(head, ..)| head);
            for r in listed.rows.iter_mut().filter(|r| {
                r.building
                    && in_check.is_some_and(|s| {
                        s.secs.is_some()
                            && (same_title(&r.title, &s.title)
                                || head.as_deref() == Some(parts::head_of(&r.title).as_str()))
                    })
            }) {
                r.part = next_part(&r.title, &r.md);
            }
            price(&mut listed.rows, prices.built, usual, prices.unit, building);
            listed
        };
        out.push((*name, listed));
    }
    out
}

fn next_part(title: &str, md: &str) -> String {
    let n = Parts::hand(md) + 1;
    let words = parts::lines_of(md)
        .into_iter()
        .find(|l| l.n == n)
        .map_or(String::new(), |l| l.words);
    parts::part_title(
        &parts::head_of(title),
        n,
        parts::parts_of(md).and_then(|p| p.total),
        &words,
    )
}

#[cfg(test)]
#[path = "tests/queue.rs"]
mod tests;

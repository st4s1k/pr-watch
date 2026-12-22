use super::buildcosts::{Built, PriceOn};
use super::estimate::Estimate;
use super::handorder::HandOrder;
use super::holds::{PAUSE_ROWS, RUNNERS};
use super::itemcosts::Costs;
use super::items::{self, dots_off, same_title, Item, Kind, Listed, Priority, Size};
use super::order::Order;
use super::parked::waits_on_you;
use super::parts::{self, Parts};
use super::partsrow::{PartsItem, PartsRow, Where};
use super::priorityneeds::{self, Lift, Lifter};
use super::runner::Runner;
use super::settings::{self, Settings};
use super::shipping::StageState;
use super::sources::Step;
use super::stages::StageName;
use super::tools::Record;
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::control::worker::LaneWorker;
use crate::queue::pictures::{drawn, Waits};
use crate::Error;
use jiff::Timestamp;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

static SPEC: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"\bSpecs?:\s+(specs/[\w.-]+\.md)\b"));

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct QueueRow {
    pub n: usize,
    pub id: String,
    pub title: String,
    pub size: Option<Size>,
    pub kind: Option<Kind>,
    pub building: bool,
    pub priority: Priority,
    pub priority_by: Option<String>,
    pub lifted_by: Option<Lifter>,
    pub waits: String,
    pub waits_short: String,
    pub after: Vec<String>,
    pub after_parked: Vec<String>,
    pub spec: String,
    pub picture: Vec<String>,
    pub drawn: bool,
    pub no_agent: bool,
    pub md: String,
    pub part: String,
    pub parts: Option<PartsRow>,
    pub cost: Option<f64>,
    pub window_pct: Option<f64>,
    pub minutes: Option<f64>,
    pub spent: Option<f64>,
    pub ran: Option<u64>,
    pub source: Option<Step>,
    pub estimate: Option<Estimate>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub unknown_why: Option<String>,
}

impl QueueRow {
    pub fn on_subscription(&self) -> bool {
        self.source.is_none_or(|s| s == Step::Subscription)
    }

    pub fn held(&self) -> bool {
        !self.waits.is_empty()
    }

    pub fn left_cost(&self) -> f64 {
        if self.building {
            0.0
        } else {
            self.cost.unwrap_or(0.0)
        }
    }

    pub fn claim_cost(&self) -> f64 {
        let cost = self.cost.unwrap_or(0.0);
        match self
            .parts
            .as_ref()
            .and_then(|p| p.total.map(|t| (p.part, t)))
        {
            Some((part, total)) if self.building => {
                cost * f64::from(total.saturating_sub(part)) / f64::from(total.max(1))
            }
            _ => cost,
        }
    }

    pub fn picture_words(&self) -> &'static str {
        match (self.picture.is_empty(), self.drawn, self.no_agent) {
            (true, _, _) => "",
            (false, true, _) => "picture drawn, waits for your Yes",
            (false, false, true) => "needs a picture, start the mockup agent",
            (false, false, false) => "needs a picture",
        }
    }

    pub fn has_estimate(&self) -> bool {
        let cost = match &self.estimate {
            Some(e) => e.value.is_some(),
            None => self.window_pct.is_some(),
        };
        self.minutes.is_some() || cost
    }

    pub fn takes(&self) -> String {
        let min = self
            .minutes
            .map(|m| format!("about {}\u{a0}min", m.round()));
        let (est, has_value) = match &self.estimate {
            Some(e) => (Some(e.short()), e.value.is_some()),
            None => match self.window_pct {
                Some(p) if p < 0.1 => (Some("under 0.1 % Claude week".to_string()), true),
                Some(p) => (Some(format!("~{p:.1} % Claude week")), true),
                None => (None, false),
            },
        };
        match (min, est) {
            (Some(m), Some(e)) if has_value => format!("Its build takes {m} and {e}."),
            (Some(m), Some(e)) => format!("Its build takes {m} ({e})."),
            (Some(m), None) => format!("Its build takes {m}."),
            (None, Some(e)) if has_value => format!("Its build takes {e}."),
            (None, Some(e)) => crate::progress::lines::Lines::sentence(&e),
            (None, None) => "No build to go by yet.".into(),
        }
    }

    pub fn by_needs(mut left: Vec<&QueueRow>) -> Vec<&QueueRow> {
        let mut out: Vec<&QueueRow> = vec![];
        while !left.is_empty() {
            let ready = |x: &&QueueRow| !x.after.iter().any(|n| left.iter().any(|o| o.id == *n));
            let at = left.iter().position(ready).unwrap_or(0);
            out.push(left.remove(at));
        }
        out
    }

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

    pub fn after_need(&self, next: &[&QueueRow]) -> String {
        self.after
            .iter()
            .max_by_key(|n| next.iter().position(|o| o.id == **n))
            .cloned()
            .unwrap_or_default()
    }
}

pub struct Prices<'a> {
    pub built: &'a [Built],
    pub items: &'a Costs,
    pub usual: &'a [(&'static str, Option<f64>)],
    pub unit: Option<f64>,
    pub tools_ran: Option<u64>,
    pub tools_spent: Option<f64>,
    pub settings: Option<&'a Settings>,
    pub log: &'a [String],
}

fn lane_key(id: &str) -> &'static str {
    settings::LANES
        .iter()
        .find(|(_, own)| *own == id)
        .map_or("", |(key, _)| *key)
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum At {
    Queued,
    Parked,
    Later,
    Done,
}

pub(crate) type Known = HashMap<String, (Item, At)>;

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
                let total = parts::total_of_item(&text_of(id).unwrap_or_default());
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

pub(crate) fn text_in(kept: &mut Kept, queue: &Path, known: &Known, id: &str) -> Option<String> {
    let (item, _) = known.get(id).filter(|(_, at)| *at != At::Done)?;
    let md = item.read_md(|rel| kept.read(&queue.join(rel)));
    (!md.is_empty()).then_some(md)
}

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
        priority: item.priority(),
        priority_by: item.priority_by.clone(),
        spec: spec.map_or(String::new(), |p| p.display().to_string()),
        ..QueueRow::default()
    }
}

fn by_priority(rows: Vec<QueueRow>, lifts: &[Lift], hand: &HandOrder) -> Vec<QueueRow> {
    let lifted = |mut r: QueueRow| {
        if let Some(l) = lifts.iter().find(|l| l.id == r.id) {
            (r.priority, r.lifted_by) = (l.level, l.by.clone());
        }
        r
    };
    let (mut building, rest): (Vec<_>, Vec<_>) =
        rows.into_iter().map(lifted).partition(|r| r.building);
    let rest = rest.into_iter().map(|r| (r.priority, r.id.clone(), r));
    building.extend(hand.arrange(rest.collect()));
    building
}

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
        let done = items::fields_in(kept, queue, &format!("done/{id}"));
        let item = done
            .rows
            .into_iter()
            .map(|(i, _, _)| i)
            .find(|i| same_title(&i.title, title))?;
        let md = item.read_md(|rel| kept.read(&queue.join(rel)));
        Some((item, md.trim().to_string()))
    })?;
    Some(QueueRow {
        building: true,
        ..row(&item, &md, tools, 1)
    })
}

fn lane(
    kept: &mut Kept,
    tools: &Path,
    known_of: &mut Option<Known>,
    ids: (&str, &str),
    (building, out): (Option<&str>, &[&str]),
    lifts: &[Lift],
    now: Timestamp,
) -> Listed<QueueRow> {
    let (queue, state) = (
        DevHome::of(tools).join("queue"),
        DevHome::of(tools).join("state"),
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
        *known_of = Some(known(kept, &queue));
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
            .any(|t| matches_in_flight(t, &item.title))
        {
            continue;
        }
        let mut r = row(item, md, tools, rows.len() + 1);
        r.parts = Where {
            repo: &tools.join(".."),
            plans: &state.join("plans"),
            lane: ids.0,
            tip: "",
            checks: false,
        }
        .queued(
            kept,
            &PartsItem {
                id: &item.id,
                md,
                title: &item.title,
            },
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
            r.picture.clone_from(&w.missing);
            r.drawn = drawn(w, &home);
            r.no_agent = !w.agent;
            if r.waits.is_empty() {
                r.waits = r.picture_words().to_string();
            }
        }
        rows.push(r);
    }
    Listed {
        rows: by_priority(rows, lifts, &HandOrder::read(kept, &state, ids.0)),
        bad: listed.bad,
    }
}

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
    let lifts = priorityneeds::lift(kept, tools);
    for (id, name) in &PAUSE_ROWS[..RUNNERS] {
        let usual = prices
            .usual
            .iter()
            .find(|(key, _)| key == name)
            .and_then(|(_, m)| *m);
        let key = lane_key(id);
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
                &lifts,
                now,
            );
            Estimate::price_on(
                &mut listed.rows,
                &PriceOn {
                    built: prices.built,
                    items: prices.items,
                    usual,
                    unit: prices.unit,
                    building: None,
                    settings: prices.settings,
                    lane_key: key,
                    now,
                    log: prices.log,
                },
            );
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
            let in_check = runner
                .and_then(|r| r.ship.as_ref())
                .filter(|s| !s.parked && s.push != StageState::Done);
            let others = excluded_for_lane(name, runners);
            let mut listed = lane(
                kept,
                tools,
                &mut known_of,
                (id, name),
                (building.map(|b| b.item.as_str()), &others),
                &lifts,
                now,
            );
            for r in listed.rows.iter_mut().filter(|r| {
                r.building
                    && in_check
                        .is_some_and(|s| s.secs.is_some() && parts::same_item(&s.title, &r.title))
            }) {
                r.part = next_part(&r.title, &r.md);
            }
            Estimate::price_on(
                &mut listed.rows,
                &PriceOn {
                    built: prices.built,
                    items: prices.items,
                    usual,
                    unit: prices.unit,
                    building,
                    settings: prices.settings,
                    lane_key: key,
                    now,
                    log: prices.log,
                },
            );
            listed
        };
        out.push((*name, listed));
    }
    out
}

fn shipping_title(r: &Runner) -> Option<&str> {
    r.ship
        .as_ref()
        .filter(|s| !s.parked && s.push != StageState::Done)
        .map(|s| s.title.as_str())
}

fn excluded_for_lane<'a>(
    name: &str,
    runners: &'a [(&'static str, Result<Runner, Error>)],
) -> Vec<&'a str> {
    let primary = runners
        .iter()
        .find(|(key, _)| *key == name)
        .and_then(|(_, r)| r.as_ref().ok())
        .and_then(shipping_title);
    let extra = runners
        .iter()
        .filter(|(key, _)| LaneWorker::of_key(key).is_some_and(|b| b.row.1 == name))
        .filter_map(|(_, r)| r.as_ref().ok())
        .flat_map(|r| {
            r.building
                .as_ref()
                .map(|b| b.item.as_str())
                .into_iter()
                .chain(shipping_title(r))
        });
    extra.chain(primary).collect()
}

pub(crate) fn matches_in_flight(said: &str, item: &str) -> bool {
    let clean = said
        .split(" (from its parked build ")
        .next()
        .unwrap_or(said);
    if parts::same_item(clean, item) {
        return true;
    }
    let norm = |s: &str| dots_off(s).split_whitespace().collect::<Vec<_>>().join(" ");
    let (a, b) = (norm(clean), norm(item));
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    !short.is_empty()
        && long.starts_with(&short)
        && (short.len() >= 20
            || (short.len() >= 8
                && long
                    .as_bytes()
                    .get(short.len())
                    .is_some_and(|c| !c.is_ascii_alphanumeric())))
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

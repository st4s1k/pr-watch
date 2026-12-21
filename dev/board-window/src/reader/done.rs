use super::buildcosts::{Built, PriceOn};
use super::cloudcompare::Compare;
use super::donegit::{in_lane, live_on_main, queue_commits, shown_at, Commit, Live};
use super::estimate::{CostUnit, Estimate};
use super::holds::{iso, PAUSE_ROWS, RUNNERS};
use super::itemcosts::ItemCost;
use super::items::{title_words, Priority, Size};
use super::queue::Prices;
use super::settings;
use super::sources::{Pool, Step, Way};
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::control::worker::LaneWorker;
use crate::room::plain;
use crate::runners::{APP_BUGS, APP_FEATURES};
use crate::Error;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::path::Path;

const ESTIMATE_HOVER: &str = "estimate, the log has no real cost";
const LOG_READY: &str = "build session: READY ";

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct DoneRow {
    pub day: String,
    pub title: String,
    pub sha: String,
    #[serde(default)]
    pub md: String,
    #[serde(default)]
    pub size: String,
    #[serde(default)]
    pub priority: Priority,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub effort: Option<String>,
    #[serde(default)]
    pub cost: Option<Estimate>,
    #[serde(default)]
    pub cost_is_estimate: bool,
    #[serde(default)]
    pub cost_hover: Option<String>,
    #[serde(default)]
    pub unknown_why: Option<String>,
}

pub type LaneDone = Result<Vec<DoneRow>, String>;

pub struct Read {
    pub lanes: Vec<(&'static str, LaneDone)>,
    pub marks: Vec<(&'static str, Option<String>)>,
}

const TOOLS: &str = "tools";

pub(crate) fn name(key: &str) -> &'static str {
    if let Some(LaneWorker { row: lane, n }) = LaneWorker::of_key(key) {
        return LaneWorker::kept(format!("{} {n}", name(lane.1)));
    }
    match key {
        "queue" => APP_FEATURES,
        "bugs" => APP_BUGS,
        "testfix" => "Tests",
        "tools" => "Tools",
        _ => "Refactor",
    }
}

pub fn unread(read: &Read) -> Vec<String> {
    read.lanes
        .iter()
        .filter_map(|(key, d)| Some(format!("{}'s Done: {}", name(key), d.as_ref().err()?)))
        .collect()
}

fn mark(
    kept: &mut Kept,
    state: &Path,
    moved: bool,
    id: &str,
    key: &str,
) -> Result<Option<jiff::Timestamp>, Error> {
    let file = format!("lane-{}.json", if moved { id } else { key });
    let Some(text) = kept.read(&state.join(file)) else {
        return Ok(None);
    };
    let bad = |t: &str| {
        Error::Unread(format!(
            "Mark all seen's time does not read: \"{}\"",
            t.trim()
        ))
    };
    let json = serde_json::from_str::<Value>(&text).map_err(|_| bad(&text))?;
    let Some(seen) = json.get("doneSeen").and_then(Value::as_str) else {
        return Ok(None);
    };
    let first = seen.split_whitespace().next().unwrap_or("");
    match first {
        "" => Ok(None),
        t => iso(t).map(Some).ok_or_else(|| bad(t)),
    }
}

#[derive(Default)]
struct ItemMeta {
    id: String,
    md: String,
    size: String,
    kind: String,
    priority: Priority,
}

fn item_of(kept: &mut Kept, repo: &Path, tools: &Path, id: &str, c: &Commit) -> ItemMeta {
    let queue = DevHome::of(tools).join("queue");
    let base = c.file.rsplit('/').next().unwrap_or(&c.file);
    let done = format!("done/{id}/{base}");
    let json = kept
        .json(&queue.join(&c.file))
        .or_else(|| kept.json(&queue.join(&done)))
        .or_else(|| {
            [&c.file, &done]
                .into_iter()
                .find_map(|p| serde_json::from_str(&shown_at(kept, repo, &c.queue, p)?).ok())
        });
    let Some(json) = json else {
        return ItemMeta::default();
    };
    let md = [
        json["id"].as_str().map(|id| format!("items/{id}.md")),
        json["content"][0].as_str().map(str::to_string),
    ]
    .into_iter()
    .flatten()
    .find_map(|p| {
        kept.read(&queue.join(&p))
            .or_else(|| shown_at(kept, repo, &c.queue, &p))
    });
    let item_id = json["id"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| base.strip_suffix(".json").unwrap_or(base))
        .to_string();
    let size = json["size"].as_str().unwrap_or("").to_string();
    let kind = json["kind"].as_str().unwrap_or("").to_string();
    ItemMeta {
        id: item_id,
        md: md.unwrap_or_default().trim().to_string(),
        size,
        kind,
        priority: priority_of(&json),
    }
}

fn priority_of(json: &Value) -> Priority {
    json["priority"]
        .as_str()
        .and_then(Priority::of_word)
        .unwrap_or(if json["vip"] == true {
            Priority::High
        } else {
            Priority::Medium
        })
}

fn live_in_flight(kept: &mut Kept, state: &Path) -> Option<String> {
    let r = super::tools::record_for(kept, state, 1).ok()??;
    (r.stage == super::stages::StageName::Live).then(|| plain(&r.item))
}

struct OnMain<'a> {
    live: &'a [Live],
    titled: HashMap<String, &'a Live>,
}

impl<'a> OnMain<'a> {
    fn of(live: &'a [Live]) -> Self {
        let mut titled = HashMap::new();
        for l in live {
            titled.entry(plain(&l.subject)).or_insert(l);
        }
        OnMain { live, titled }
    }

    fn find(&self, c: &Commit) -> Option<&'a Live> {
        let by_sha = self
            .live
            .iter()
            .find(|l| !c.sha.is_empty() && l.sha.starts_with(&c.sha));
        by_sha.or_else(|| self.titled.get(&plain(&c.title)).copied())
    }
}

fn shown(c: &Commit, main: Option<&OnMain>) -> Option<(jiff::Timestamp, String)> {
    let Some(main) = main else {
        return Some((c.at, c.sha.clone()));
    };
    let found = main.find(c)?;
    Some((found.at, found.sha.chars().take(7).collect()))
}

fn row(at: jiff::Timestamp, sha: String, c: &Commit) -> DoneRow {
    let day = at
        .to_zoned(jiff::tz::TimeZone::system())
        .strftime("%m-%d %H:%M")
        .to_string();
    DoneRow {
        day,
        title: plain(&c.title),
        sha,
        md: String::new(),
        size: String::new(),
        priority: Priority::default(),
        id: String::new(),
        kind: String::new(),
        model: None,
        effort: None,
        cost: None,
        cost_is_estimate: false,
        cost_hover: None,
        unknown_why: None,
    }
}

pub fn read(kept: &mut Kept, tools: &Path) -> Read {
    let (state, repo) = (DevHome::of(tools).join("state"), tools.join(".."));
    let moved = kept.read(&state.join(".lane-ids")).is_some();
    let all = queue_commits(kept, &repo);
    let oldest_app = all.as_ref().ok().and_then(|cs| {
        cs.iter()
            .filter(|c| !in_lane(&c.file, TOOLS))
            .map(|c| c.at)
            .min()
    });
    let live =
        oldest_app.map(|at| live_on_main(kept, &repo, at - jiff::SignedDuration::from_hours(24)));
    let on_main = live
        .as_ref()
        .map(|l| l.as_deref().map(OnMain::of).map_err(Error::again));
    let flight = live_in_flight(kept, &state);
    let mut out = vec![];
    let mut marks = vec![];
    for (id, key) in &PAUSE_ROWS[..RUNNERS] {
        let at = mark(kept, &state, moved, id, key).ok().flatten();
        marks.push((
            *key,
            at.map(|t| {
                t.to_zoned(jiff::tz::TimeZone::system())
                    .strftime("%Y-%m-%d %H:%M")
                    .to_string()
            }),
        ));
        let done = all.as_ref().map_err(Error::again).and_then(|commits| {
            let seen = mark(kept, &state, moved, id, key)?;
            let main = match (*key == TOOLS, &on_main) {
                (false, Some(m)) => Some(m.as_ref().map_err(Error::again)?),
                _ => None,
            };
            let mut rows = vec![];
            for c in commits.iter().filter(|c| in_lane(&c.file, id)) {
                let Some((at, sha)) = shown(c, main) else {
                    continue;
                };
                let in_flight =
                    *key == TOOLS && flight.as_deref() == Some(plain(&c.title).as_str());
                if !in_flight && seen.is_none_or(|s| at >= s) {
                    rows.push((at, sha, c));
                }
            }
            rows.sort_by_key(|r| Reverse(r.0));
            let mut pushed = HashSet::new();
            rows.retain(|(_, sha, c)| {
                sha.is_empty() || pushed.insert((plain(&c.title), sha.clone()))
            });
            Ok(rows
                .into_iter()
                .map(|(at, sha, c)| {
                    let meta = item_of(kept, &repo, tools, id, c);
                    DoneRow {
                        id: meta.id,
                        md: meta.md,
                        size: meta.size,
                        kind: meta.kind,
                        priority: meta.priority,
                        ..row(at, sha, c)
                    }
                })
                .collect())
        });
        out.push((*key, done.map_err(|why| why.to_string())));
    }
    Read { lanes: out, marks }
}

struct RealCost {
    cost: Estimate,
    hover: Option<String>,
}

struct LogBuild {
    units: Option<f64>,
    usd: Option<f64>,
    tokens: Option<f64>,
    model: Option<String>,
    effort: Option<String>,
}

struct Named {
    shas: Vec<(String, usize)>,
    exact: HashMap<String, Vec<usize>>,
    titles: HashMap<String, Vec<usize>>,
}

impl Named {
    fn of<'a>(readies: impl IntoIterator<Item = &'a str>) -> Named {
        let mut named = Named {
            shas: vec![],
            exact: HashMap::new(),
            titles: HashMap::new(),
        };
        for (at, ready) in readies.into_iter().enumerate() {
            let (sha, title) = ready.split_once(' ').unwrap_or((ready, ""));
            if !sha.is_empty() {
                named.shas.push((sha.to_string(), at));
                named.exact.entry(sha.to_string()).or_default().push(at);
            }
            if !title.is_empty() {
                named.titles.entry(title_words(title)).or_default().push(at);
            }
        }
        named.shas.sort_unstable();
        named
    }

    fn find(&self, sha: &str, title: &str) -> Vec<usize> {
        let mut found = vec![];
        if !sha.is_empty() {
            let from = self.shas.partition_point(|(s, _)| s.as_str() < sha);
            found.extend(
                self.shas[from..]
                    .iter()
                    .take_while(|(s, _)| s.starts_with(sha))
                    .map(|(_, at)| *at),
            );
            for (end, _) in sha.char_indices().skip(1) {
                found.extend(self.exact.get(&sha[..end]).into_iter().flatten());
            }
        }
        found.extend(self.titles.get(&title_words(title)).into_iter().flatten());
        found.sort_unstable();
        found.dedup();
        found
    }
}

fn parse_agy_tokens(part: &str) -> Option<f64> {
    let rest = part
        .strip_prefix("Antigravity ")?
        .strip_suffix(" tokens")?
        .trim();
    if let Some(n) = rest.strip_suffix('M') {
        n.trim().parse::<f64>().ok()
    } else if let Some(n) = rest.strip_suffix('k') {
        n.trim().parse::<f64>().ok().map(|v| v / 1000.0)
    } else {
        rest.parse::<f64>().ok().map(|v| v / 1_000_000.0)
    }
}

thread_local! {
    static LOG_LINES_PARSED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub fn log_lines_parsed() -> usize {
    LOG_LINES_PARSED.with(std::cell::Cell::get)
}

fn parse_log_line(line: &str) -> Option<(&str, LogBuild)> {
    LOG_LINES_PARSED.with(|n| n.set(n.get() + 1));
    let after = line.split_once(LOG_READY)?.1;
    let parts: Vec<&str> = after.split(" · ").map(str::trim).collect();
    let ready = parts.first().copied().unwrap_or("");
    let mut out = LogBuild {
        units: None,
        usd: None,
        tokens: None,
        model: None,
        effort: None,
    };
    let mut rest = vec![];
    for &part in parts.iter().skip(1) {
        if let Some(u) = Compare::number_before(part, " M units") {
            out.units = Some(u);
        } else if let Some(after_dollar) = part.strip_prefix('$') {
            let num = after_dollar.split_whitespace().next().unwrap_or("");
            if let Ok(d) = num.parse::<f64>() {
                out.usd = Some(d);
            }
        } else if let Some(t) = parse_agy_tokens(part) {
            out.tokens = Some(t);
        } else if part != "Cloud" && !part.starts_with("workflows") && !part.starts_with("RAM peak")
        {
            rest.push(part);
        }
    }
    for pair in rest.windows(2) {
        if settings::model_ok(pair[0]) && settings::JOB_EFFORTS.contains(&pair[1]) {
            out.model = Some(pair[0].to_string());
            out.effort = Some(pair[1].to_string());
            break;
        }
    }
    Some((ready, out))
}

fn real_from_item(ic: &ItemCost, unit: Option<f64>) -> Option<RealCost> {
    let step = ic.step();
    match step {
        Step::Subscription => {
            let pct = ic.real_pct.or_else(|| {
                ic.real_units
                    .zip(unit)
                    .map(|(u, w)| super::prices::Prices::window_pct(u, w))
            })?;
            Some(RealCost {
                cost: Estimate {
                    source: step,
                    unit: CostUnit::ClaudeWeekPct,
                    value: Some(pct),
                    has_fallback: false,
                },
                hover: ic.real_units.map(|u| format!("{u:.2} M units")),
            })
        }
        s if s.is_api() => Some(RealCost {
            cost: Estimate {
                source: s,
                unit: CostUnit::Dollars,
                value: Some(ic.real_usd?),
                has_fallback: false,
            },
            hover: None,
        }),
        _ => {
            if let Some(pct) = ic.real_quota_pct {
                Some(RealCost {
                    cost: Estimate {
                        source: step,
                        unit: CostUnit::QuotaPct,
                        value: Some(pct),
                        has_fallback: false,
                    },
                    hover: ic.real_units.map(Estimate::format_tokens),
                })
            } else {
                Some(RealCost {
                    cost: Estimate {
                        source: step,
                        unit: CostUnit::Tokens,
                        value: Some(ic.real_units?),
                        has_fallback: false,
                    },
                    hover: None,
                })
            }
        }
    }
}

fn real_from_built(matched: &[&Built], unit: Option<f64>) -> Option<RealCost> {
    let step = matched.last()?.source;
    let same: Vec<&Built> = matched
        .iter()
        .copied()
        .filter(|b| b.source == step)
        .collect();
    match step {
        Step::Subscription => {
            let total: f64 = same.iter().map(|b| b.units).sum();
            let pct = unit.map(|w| super::prices::Prices::window_pct(total, w))?;
            Some(RealCost {
                cost: Estimate {
                    source: step,
                    unit: CostUnit::ClaudeWeekPct,
                    value: Some(pct),
                    has_fallback: false,
                },
                hover: Some(format!("{total:.2} M units")),
            })
        }
        s if s.is_api() => {
            let mut found = false;
            let mut total = 0.0;
            for b in same {
                if let Some(d) = b.usd {
                    total += d;
                    found = true;
                }
            }
            found.then_some(RealCost {
                cost: Estimate {
                    source: s,
                    unit: CostUnit::Dollars,
                    value: Some(super::prices::Prices::round(total, 4)),
                    has_fallback: false,
                },
                hover: None,
            })
        }
        _ => {
            let mut has_quota = false;
            let mut total_quota = 0.0;
            let mut total_tokens = 0.0;
            for b in same {
                total_tokens += b.units;
                if let Some(p) = b.quota_pct {
                    total_quota += p;
                    has_quota = true;
                }
            }
            if has_quota {
                Some(RealCost {
                    cost: Estimate {
                        source: step,
                        unit: CostUnit::QuotaPct,
                        value: Some(super::prices::Prices::round(total_quota, 2)),
                        has_fallback: false,
                    },
                    hover: (total_tokens > 0.0).then(|| Estimate::format_tokens(total_tokens)),
                })
            } else {
                (total_tokens > 0.0).then_some(RealCost {
                    cost: Estimate {
                        source: step,
                        unit: CostUnit::Tokens,
                        value: Some(total_tokens),
                        has_fallback: false,
                    },
                    hover: None,
                })
            }
        }
    }
}

fn real_from_log(matched: &[&LogBuild], unit: Option<f64>) -> Option<RealCost> {
    let usd: f64 = matched.iter().filter_map(|l| l.usd).sum();
    if matched.iter().any(|l| l.usd.is_some()) {
        return Some(RealCost {
            cost: Estimate {
                source: Step::Api,
                unit: CostUnit::Dollars,
                value: Some(super::prices::Prices::round(usd, 4)),
                has_fallback: false,
            },
            hover: None,
        });
    }
    if matched.iter().any(|l| l.tokens.is_some()) {
        let total: f64 = matched.iter().filter_map(|l| l.tokens).sum();
        let model = matched
            .iter()
            .rev()
            .find_map(|l| l.model.as_deref())
            .unwrap_or("");
        let pool = Pool::of_model(model).unwrap_or(Pool::Gemini);
        return Some(RealCost {
            cost: Estimate {
                source: Step::Agy(pool, Way::Subscription),
                unit: CostUnit::Tokens,
                value: Some(total),
                has_fallback: false,
            },
            hover: None,
        });
    }
    if matched.iter().any(|l| l.units.is_some()) {
        let total: f64 = matched.iter().filter_map(|l| l.units).sum();
        let pct = unit.map(|w| super::prices::Prices::window_pct(total, w))?;
        return Some(RealCost {
            cost: Estimate {
                source: Step::Subscription,
                unit: CostUnit::ClaudeWeekPct,
                value: Some(pct),
                has_fallback: false,
            },
            hover: Some(format!("{total:.2} M units")),
        });
    }
    None
}

struct Ledger<'a> {
    built: &'a [Built],
    built_named: Named,
    logged: Vec<(&'a str, LogBuild)>,
    log_named: Named,
}

impl<'a> Ledger<'a> {
    fn of(prices: &Prices<'a>) -> Ledger<'a> {
        let logged: Vec<(&str, LogBuild)> = prices
            .log
            .iter()
            .filter_map(|l| parse_log_line(l))
            .collect();
        Ledger {
            built: prices.built,
            built_named: Named::of(prices.built.iter().map(|b| b.ready.as_str())),
            log_named: Named::of(logged.iter().map(|(ready, _)| *ready)),
            logged,
        }
    }

    fn built(&self, row: &DoneRow) -> Vec<&'a Built> {
        let found = self.built_named.find(&row.sha, &row.title);
        found.into_iter().map(|at| &self.built[at]).collect()
    }

    fn log(&self, row: &DoneRow) -> Vec<&LogBuild> {
        let found = self.log_named.find(&row.sha, &row.title);
        found.into_iter().map(|at| &self.logged[at].1).collect()
    }
}

pub fn price(lanes: &mut [(&'static str, LaneDone)], prices: &Prices, now: Timestamp) {
    let ledger = Ledger::of(prices);
    for (lane_key, done) in lanes.iter_mut() {
        let Ok(rows) = done else { continue };
        let on = PriceOn {
            built: prices.built,
            items: prices.items,
            usual: None,
            unit: prices.unit,
            building: None,
            settings: prices.settings,
            lane_key,
            now,
            log: prices.log,
        };
        for row in rows.iter_mut() {
            let matched_built = ledger.built(row);
            let matched_log = ledger.log(row);
            let built_by = matched_built
                .iter()
                .rev()
                .find(|b| !b.model.is_empty())
                .map(|b| (b.model.clone(), b.effort.clone()));
            let log_by = matched_log
                .iter()
                .rev()
                .find_map(|l| l.model.clone().zip(l.effort.clone()));
            let logged_by = built_by.or(log_by);
            let real = (!row.id.is_empty())
                .then(|| prices.items.get(&row.id))
                .flatten()
                .and_then(|ic| real_from_item(ic, prices.unit))
                .or_else(|| real_from_built(&matched_built, prices.unit))
                .or_else(|| real_from_log(&matched_log, prices.unit));
            if let Some(real) = real {
                row.model = logged_by
                    .as_ref()
                    .map(|(m, _)| m.clone())
                    .filter(|m| !m.is_empty());
                row.effort = logged_by
                    .as_ref()
                    .map(|(_, e)| e.clone())
                    .filter(|e| !e.is_empty());
                row.cost = Some(real.cost);
                row.cost_is_estimate = false;
                row.cost_hover = real.hover;
                row.unknown_why = (row.model.is_none() || row.effort.is_none())
                    .then(|| "The log has no model or effort for this build.".to_string());
                continue;
            }
            let size = Size::of_word(&row.size);
            let resolved = if size.is_none() {
                Err("No size on this item.".to_string())
            } else if let Some(s) = prices.settings {
                s.build_step(lane_key, size, now)
                    .map_err(|why| why.to_string())
            } else {
                Err("Settings were not read.".to_string())
            };
            match resolved {
                Ok(resolved) => {
                    let priced = Estimate::estimate_for(&on, &resolved, &row.size, &row.kind);
                    row.model = logged_by
                        .as_ref()
                        .map(|(m, _)| m.clone())
                        .filter(|m| !m.is_empty())
                        .or(Some(resolved.model));
                    row.effort = logged_by
                        .as_ref()
                        .map(|(_, e)| e.clone())
                        .filter(|e| !e.is_empty())
                        .or(Some(resolved.effort));
                    row.cost = Some(priced.estimate);
                    row.cost_is_estimate = true;
                    row.cost_hover = Some(ESTIMATE_HOVER.to_string());
                    row.unknown_why = None;
                }
                Err(why) => {
                    row.model = logged_by
                        .as_ref()
                        .map(|(m, _)| m.clone())
                        .filter(|m| !m.is_empty());
                    row.effort = logged_by
                        .as_ref()
                        .map(|(_, e)| e.clone())
                        .filter(|e| !e.is_empty());
                    row.cost = None;
                    row.cost_is_estimate = false;
                    row.cost_hover = None;
                    row.unknown_why = Some(why);
                }
            }
        }
    }
}

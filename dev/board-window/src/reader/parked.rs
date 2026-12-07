use super::buildcosts::{self, PriceOn};
use super::estimate::Estimate;
use super::items::{folder, lanes, titles, Item, Kind, Listed, Size};
use super::queue::Prices;
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::room::plain;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct GroomCut {
    pub id: String,
    pub lost: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ParkedRow {
    pub title: String,
    pub day: String,
    pub why: String,
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub md: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut: Option<GroomCut>,
    #[serde(default)]
    pub size: Option<Size>,
    #[serde(default)]
    pub kind: Option<Kind>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub effort: Option<String>,
    #[serde(default)]
    pub estimate: Option<Estimate>,
    #[serde(default)]
    pub unknown_why: Option<String>,
}

fn groom_cut(tools: &Path, id: &str, why: &str) -> Option<GroomCut> {
    if why != format!("waits for the maintainer, delete or keep? Topic delete-{id}") {
        return None;
    }
    let text =
        std::fs::read_to_string(DevHome::of(tools).join(format!("topics/delete-{id}.md"))).ok()?;
    let waiting = text
        .lines()
        .find_map(|l| l.strip_prefix("State: ").map(str::trim))
        .is_some_and(|s| s.starts_with("waiting"));
    if !waiting {
        return None;
    }
    let lost = text
        .lines()
        .find_map(|l| l.strip_prefix("Lost if deleted:").map(str::trim))
        .unwrap_or("")
        .to_string();
    Some(GroomCut {
        id: id.to_string(),
        lost,
    })
}

fn known(wait: &str) -> bool {
    let w = wait.trim().to_lowercase();
    let step = w
        .strip_prefix("state machine step ")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()));
    step || w == "maintenance mode"
        || w == "the maintainer's word"
        || w == "the maintainer\u{2019}s word"
        || w == "the maintainers word"
}

fn wait_label(waits: &[String]) -> String {
    match waits.iter().find(|w| !known(w)) {
        Some(bad) => format!("can't check '{}'", bad.trim()),
        None if waits.is_empty() => String::new(),
        None => format!("waits: {}", waits.join("; ")),
    }
}

pub fn waits_on_you(why: &str) -> bool {
    let start = why.split(" · waits: ").next().unwrap_or(why);
    let start = start
        .split(" · can't check '")
        .next()
        .unwrap_or(start)
        .trim()
        .to_lowercase();
    !(start.starts_with("after the switch")
        || (start.contains("waits for") && !start.contains("waits for the maintainer")))
}

fn parked_or_cut(item: &Item) -> Option<(&str, String)> {
    match (&item.parked, &item.cut) {
        (Some(p), _) => Some((&p.at, p.why.clone())),
        (None, Some(c)) => Some((&c.at, format!("cut: {}", c.why))),
        _ => None,
    }
}

pub fn read(kept: &mut Kept, tools: &Path) -> Vec<(&'static str, Listed<ParkedRow>)> {
    let queue = DevHome::of(tools).join("queue");
    let back: Vec<String> = lanes()
        .filter(|(_, key)| *key != "tools")
        .flat_map(|(dir, _)| titles(kept, &queue, dir))
        .collect();
    lanes()
        .map(|(dir, key)| {
            let made = folder(kept, &queue, &format!("parked/{dir}"));
            let mut out = Listed {
                rows: vec![],
                bad: made.bad,
            };
            let mut rows = vec![];
            for (item, md, file) in &made.rows {
                let Some((at, why)) = parked_or_cut(item) else {
                    out.bad.push(format!(
                        "parked/{dir}/{}.json: no parked or cut time",
                        item.id
                    ));
                    continue;
                };
                let title = plain(&item.title);
                if key == "tools" || !back.contains(&title) {
                    let cut = groom_cut(tools, &item.id, &why);
                    let why = match wait_label(&item.waits) {
                        w if w.is_empty() => why,
                        w => format!("{why} · {w}"),
                    };
                    let row = ParkedRow {
                        title,
                        day: at[5..].to_string(),
                        why,
                        file: file.display().to_string(),
                        md: md.clone(),
                        cut,
                        size: Some(item.size),
                        kind: Some(item.kind.clone()),
                        model: None,
                        effort: None,
                        estimate: None,
                        unknown_why: None,
                    };
                    rows.push((at.to_string(), row));
                }
            }
            rows.sort_by(|a, b| b.0.cmp(&a.0));
            out.rows = rows.into_iter().map(|(_, row)| row).collect();
            (key, out)
        })
        .collect()
}

pub fn price(lanes: &mut [(&'static str, Listed<ParkedRow>)], prices: &Prices, now: Timestamp) {
    for (lane_key, listed) in lanes.iter_mut() {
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
        for row in &mut listed.rows {
            let resolved = if row.size.is_none() {
                Err("No size on this item.".to_string())
            } else if let Some(settings) = prices.settings {
                settings
                    .build_step(lane_key, row.size, now)
                    .map_err(|why| why.to_string())
            } else {
                Err("Settings were not read.".to_string())
            };
            match resolved {
                Ok(resolved) => {
                    let size = row.size.map_or("", Size::word);
                    let kind = row.kind.as_ref().map_or("", Kind::word);
                    let priced = buildcosts::estimate_for(&on, &resolved, size, kind);
                    row.model = Some(resolved.model);
                    row.effort = Some(resolved.effort);
                    row.estimate = Some(priced.estimate);
                    row.unknown_why = None;
                }
                Err(why) => {
                    row.model = None;
                    row.effort = None;
                    row.estimate = None;
                    row.unknown_why = Some(why);
                }
            }
        }
    }
}

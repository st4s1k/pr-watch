// Every lane's Parked rows, from the item files in dev/queue/parked/<folder>/ (the item "The devboard reads Parked,
// Later and the Waiting card itself in Rust", the read in Rust, part 2): the time and why of its `parked` (or `cut`)
// field, what it waits for, its file (Unpark needs it) and its text; newest first. A file that fails its checks is a
// line in `bad`.
use super::items::{folder, lanes, titles, Item, Listed};
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::room::plain;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// One parked item: its title, its time ("10-27 12:00"), why, the file it is in and its text ("" when none)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ParkedRow {
    pub title: String,
    pub day: String,
    pub why: String,
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub md: String,
}

/// What a wait is: met by a step done, by maintenance mode, or by the maintainer's word; else unknown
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

/// The words a parked row shows for its waits: "" for none
fn wait_label(waits: &[String]) -> String {
    match waits.iter().find(|w| !known(w)) {
        Some(bad) => format!("can't check '{}'", bad.trim()),
        None if waits.is_empty() => String::new(),
        None => format!("waits: {}", waits.join("; ")),
    }
}

/// Whether a parked row waits on you, by its why (DECISIONS "Needs your answer lists only what waits on you"): judged on the
/// words before the wait's tail (" · waits: ..." or " · can't check '...'"), in any case. It does not when it says "after
/// the switch", or "waits for" something but not "waits for the maintainer": it waits for an event or another item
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

/// When and why the item was parked, or cut ("cut: <why>")
fn parked_or_cut(item: &Item) -> Option<(&str, String)> {
    match (&item.parked, &item.cut) {
        (Some(p), _) => Some((&p.at, p.why.clone())),
        (None, Some(c)) => Some((&c.at, format!("cut: {}", c.why))),
        _ => None,
    }
}

/// Each lane's parked rows, keyed as the read keys its lanes. A row whose title is queued again in app, bugs, tests or
/// rust is a half-done Unpark: left out (Tools keeps all)
pub fn read(kept: &mut Kept, tools: &Path) -> Vec<(&'static str, Listed<ParkedRow>)> {
    let queue = DevHome::of(&tools).join("queue");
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
                    };
                    rows.push((at.to_string(), row));
                }
            }
            rows.sort_by(|a, b| b.0.cmp(&a.0)); // newest first
            out.rows = rows.into_iter().map(|(_, row)| row).collect();
            (key, out)
        })
        .collect()
}

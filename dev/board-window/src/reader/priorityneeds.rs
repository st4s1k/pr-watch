use super::holds::{PAUSE_ROWS, RUNNERS};
use super::items::{self, dots_off, Priority};
use super::parts::{need_of, parts_of};
use super::Kept;
use crate::cmds::devhome::DevHome;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;
use std::path::Path;

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Lifter {
    pub lane: String,
    pub title: String,
}

pub struct Lift {
    pub id: String,
    pub level: Priority,
    pub by: Option<Lifter>,
}

pub fn lifted(kept: &mut Kept, tools: &Path) -> Vec<(String, Priority)> {
    lift(kept, tools)
        .into_iter()
        .map(|l| (l.id, l.level))
        .collect()
}

pub fn level_of(lifted: &[(String, Priority)], id: &str, own: Priority) -> Priority {
    lifted
        .iter()
        .find(|(lifted, _)| lifted == id)
        .map_or(own, |(_, level)| *level)
}

pub fn lift(kept: &mut Kept, tools: &Path) -> Vec<Lift> {
    let queue = DevHome::of(tools).join("queue");
    let mut needs: HashMap<String, (Vec<String>, String)> = HashMap::new();
    let mut tops: Vec<(Priority, String, Lifter)> = vec![];
    for ids in &PAUSE_ROWS[..RUNNERS] {
        for (item, md, _) in items::folder(kept, &queue, ids.0).rows {
            let level = item.priority();
            if level >= Priority::High {
                let lifter = Lifter {
                    lane: ids.1.to_string(),
                    title: dots_off(&item.title),
                };
                tops.push((level, item.id.clone(), lifter));
            }
            needs.insert(item.id, (item.needs, md));
        }
    }
    tops.sort_by_key(|(level, ..)| Reverse(*level));
    let mut seen = HashSet::new();
    let mut out = vec![];
    for (level, top, lifter) in &tops {
        for id in lifted_of(std::slice::from_ref(top), &needs) {
            if !seen.insert(id.clone()) {
                continue;
            }
            let own = tops.iter().any(|(own, i, _)| *i == id && own >= level);
            out.push(Lift {
                by: (!own).then(|| lifter.clone()),
                id,
                level: *level,
            });
        }
    }
    out
}

pub fn lifted_of<S: BuildHasher>(
    marked: &[String],
    items: &HashMap<String, (Vec<String>, String), S>,
) -> Vec<String> {
    let (mut ids, mut seen) = (vec![], HashSet::new());
    for id in marked {
        visit(id, items, &mut seen, &mut ids);
    }
    ids
}

fn visit<S: BuildHasher>(
    id: &str,
    items: &HashMap<String, (Vec<String>, String), S>,
    seen: &mut HashSet<String>,
    out: &mut Vec<String>,
) {
    let Some((needs, _)) = items.get(id) else {
        return;
    };
    if !seen.insert(id.to_string()) {
        return;
    }
    for need in needs {
        let (of, part) = need_of(need);
        let built = |n| {
            items
                .get(of)
                .and_then(|(_, md)| parts_of(md))
                .is_some_and(|p| p.built >= n)
        };
        if !part.is_some_and(built) {
            visit(of, items, seen, out);
        }
    }
    out.push(id.to_string());
}

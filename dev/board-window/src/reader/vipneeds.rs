// A VIP waits for what it needs, and what it needs counts as VIP too, all the way down, in any lane (the maintainer,
// 2026-11-03). Worked out here when the queue is read, never written as marks. Twin of runner/ts/vipneeds.ts.
use super::holds::{PAUSE_ROWS, RUNNERS};
use super::items::{self, dots_off};
use super::queue::vip_titles;
use super::Kept;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// The marked item that lifts a row: its title and its lane, as `unvip <lane> <title>` takes them
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Lifter {
    pub lane: String,
    pub title: String,
}

/// A lifted id; `by` is the first marked item (in build order) that lifts it, none for a marked item itself
pub struct Lift {
    pub id: String,
    pub by: Option<Lifter>,
}

/// The ids the VIP marks of every lane lift, in build order: each item's needs (queued ones) come before it, in need order
pub fn lifted(kept: &mut Kept, tools: &Path) -> Vec<String> {
    lift(kept, tools).into_iter().map(|l| l.id).collect()
}

/// The same, each with the marked item that lifts it
pub fn lift(kept: &mut Kept, tools: &Path) -> Vec<Lift> {
    let (queue, state) = (tools.join("queue"), tools.join("state"));
    let moved = kept.read(&state.join(".lane-ids")).is_some();
    let mut needs: HashMap<String, Vec<String>> = HashMap::new();
    let mut marked: Vec<(String, Lifter)> = vec![];
    for ids in &PAUSE_ROWS[..RUNNERS] {
        let found = items::folder(kept, &queue, ids.0).rows;
        for title in vip_titles(kept, &state, moved, *ids) {
            let at = found.iter().find(|(i, _, _)| dots_off(&i.title) == dots_off(&title));
            marked.extend(at.map(|(i, _, _)| (i.id.clone(), Lifter { lane: ids.1.to_string(), title: dots_off(&i.title) })));
        }
        needs.extend(found.into_iter().map(|(i, _, _)| (i.id, i.needs)));
    }
    let (mut ids, mut seen) = (vec![], HashSet::new());
    let mut by: HashMap<String, Lifter> = HashMap::new();
    for (id, lifter) in &marked {
        let from = ids.len();
        visit(id, &needs, &mut seen, &mut ids);
        for id in &ids[from..] {
            by.entry(id.clone()).or_insert_with(|| lifter.clone());
        }
    }
    let own: HashSet<&String> = marked.iter().map(|(id, _)| id).collect();
    ids.into_iter().map(|id| Lift { by: if own.contains(&id) { None } else { by.remove(&id) }, id }).collect()
}

/// `id` after its needs; one not queued, or already seen (also a loop of needs), is passed over
fn visit(id: &str, needs: &HashMap<String, Vec<String>>, seen: &mut HashSet<String>, out: &mut Vec<String>) {
    let Some(of) = needs.get(id) else { return };
    if !seen.insert(id.to_string()) {
        return;
    }
    for need in of {
        visit(need, needs, seen, out);
    }
    out.push(id.to_string());
}

// A VIP waits for what it needs, and what it needs counts as VIP too, all the way down, in any lane (the maintainer,
// 2026-11-03). Worked out here when the queue is read, never written as marks. Twin of runner/ts/vipneeds.ts.
use super::holds::{PAUSE_ROWS, RUNNERS};
use super::items::{self, dots_off};
use super::queue::vip_titles;
use super::Kept;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// The ids the VIP marks of every lane lift, in build order: each item's needs (queued ones) come before it, in need order
pub fn lifted(kept: &mut Kept, tools: &Path) -> Vec<String> {
    let (queue, state) = (tools.join("queue"), tools.join("state"));
    let moved = kept.read(&state.join(".lane-ids")).is_some();
    let mut needs: HashMap<String, Vec<String>> = HashMap::new();
    let mut marked: Vec<String> = vec![];
    for ids in &PAUSE_ROWS[..RUNNERS] {
        let found = items::folder(kept, &queue, ids.0).rows;
        for title in vip_titles(kept, &state, moved, *ids) {
            let at = found.iter().find(|(i, _, _)| dots_off(&i.title) == dots_off(&title));
            marked.extend(at.map(|(i, _, _)| i.id.clone()));
        }
        needs.extend(found.into_iter().map(|(i, _, _)| (i.id, i.needs)));
    }
    let (mut out, mut seen) = (vec![], HashSet::new());
    for id in &marked {
        visit(id, &needs, &mut seen, &mut out);
    }
    out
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

use super::holds::{PAUSE_ROWS, RUNNERS};
use super::items::{self, dots_off};
use super::parts::{need_of, parts_of};
use super::queue::vip_titles;
use super::Kept;
use crate::cmds::devhome::DevHome;
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Lifter {
    pub lane: String,
    pub title: String,
}

pub struct Lift {
    pub id: String,
    pub by: Option<Lifter>,
}

pub fn lifted(kept: &mut Kept, tools: &Path) -> Vec<String> {
    lift(kept, tools).into_iter().map(|l| l.id).collect()
}

pub fn lift(kept: &mut Kept, tools: &Path) -> Vec<Lift> {
    let (queue, state) = (
        DevHome::of(tools).join("queue"),
        DevHome::of(tools).join("state"),
    );
    let moved = kept.read(&state.join(".lane-ids")).is_some();
    let mut needs: HashMap<String, (Vec<String>, String)> = HashMap::new();
    let mut marked: Vec<(String, Lifter)> = vec![];
    for ids in &PAUSE_ROWS[..RUNNERS] {
        let found = items::folder(kept, &queue, ids.0).rows;
        for title in vip_titles(kept, &state, moved, *ids) {
            let at = found
                .iter()
                .find(|(i, _, _)| dots_off(&i.title) == dots_off(&title));
            marked.extend(at.map(|(i, _, _)| {
                (
                    i.id.clone(),
                    Lifter {
                        lane: ids.1.to_string(),
                        title: dots_off(&i.title),
                    },
                )
            }));
        }
        needs.extend(found.into_iter().map(|(i, md, _)| (i.id, (i.needs, md))));
    }
    let ids = lifted_of(
        &marked.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>(),
        &needs,
    );
    let mut by: HashMap<String, Lifter> = HashMap::new();
    let mut seen = HashSet::new();
    for (id, lifter) in &marked {
        for id in lifted_of(std::slice::from_ref(id), &needs) {
            if seen.insert(id.clone()) {
                by.insert(id, lifter.clone());
            }
        }
    }
    let own: HashSet<&String> = marked.iter().map(|(id, _)| id).collect();
    ids.into_iter()
        .map(|id| Lift {
            by: if own.contains(&id) {
                None
            } else {
                by.remove(&id)
            },
            id,
        })
        .collect()
}

pub fn lifted_of(marked: &[String], items: &HashMap<String, (Vec<String>, String)>) -> Vec<String> {
    let (mut ids, mut seen) = (vec![], HashSet::new());
    for id in marked {
        visit(id, items, &mut seen, &mut ids);
    }
    ids
}

fn visit(
    id: &str,
    items: &HashMap<String, (Vec<String>, String)>,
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

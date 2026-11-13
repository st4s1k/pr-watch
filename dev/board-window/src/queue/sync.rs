// `queuedir sync` (the twin of queuedir.mjs's sync and item.mjs's readAll): the files written by hand committed, what does not fit said
// once in queue.log and in a "not queued:" line for the board's Errors, the branch pulled and pushed. One bad file never holds the
// rest (2026-11-04: one bad file held the whole queue). The caller holds the lock (cmds/queuedir.rs).
use super::pair::{read_item, to_json, FOLDERS};
use super::Queue;
use crate::reader::items::{check, lanes, Item};
use crate::Error;
use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::path::Path;

const MAX_STRAYS: usize = 5; // more files than this at once is a fault, not a stray (2026-11-08: 174 lost)

/// Every item of every lane and state, with its path under the queue folder; the faults of those it refused; the orphans
pub struct All {
    pub items: Vec<(String, Item)>,
    pub refused: Vec<String>,
    pub orphans: Vec<String>,
}

/// The file a fault line names: its first word before ": "; "" when it names none
fn file_of(fault: &str) -> &str {
    fault.split_once(": ").map(|(file, _)| file).filter(|f| !f.is_empty() && !f.contains(char::is_whitespace)).unwrap_or("")
}

/// The items/ files the JSON at `rel` names (its content), or none when it cannot be read
fn named_by(root: &Path, rel: &str) -> Vec<String> {
    let json: Value = fs::read_to_string(root.join(rel)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    json["content"].as_array().map(|c| c.iter().filter_map(|p| p.as_str().map(String::from)).collect()).unwrap_or_default()
}

/// The .json files in `dir`, sorted; none when it is not there
fn jsons_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir).map(|e| e.flatten().filter_map(|e| e.file_name().into_string().ok()).collect()).unwrap_or_default();
    names.retain(|n| n.ends_with(".json"));
    names.sort();
    names
}

/// The names of the folders in `dir`; none when it is not there
fn dirs_in(dir: &Path) -> Vec<String> {
    fs::read_dir(dir).map(|e| e.flatten().filter(|d| d.path().is_dir()).filter_map(|d| d.file_name().into_string().ok()).collect()).unwrap_or_default()
}

/// The .md files under `dir`, as paths from `base`, sorted
fn mds_under(base: &Path, dir: &Path, out: &mut Vec<String>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            mds_under(base, &path, out);
        } else if path.extension().is_some_and(|e| e == "md") {
            out.push(path.strip_prefix(base).map_or_else(|_| String::new(), |p| p.display().to_string()));
        }
    }
}

/// The lines of what does not fit: a content path with no .md, an id in two folders, an .md under items/ no item names
fn orphans(found: &[(String, Item)], mds: &[String]) -> Vec<String> {
    let mut out = vec![];
    let mut where_is: Vec<(&str, Vec<&str>)> = vec![]; // each id in the order it came, with its paths
    let mut named: HashSet<&str> = HashSet::new();
    for (rel, item) in found {
        match where_is.iter_mut().find(|(id, _)| *id == item.id) {
            Some((_, rels)) => rels.push(rel),
            None => where_is.push((&item.id, vec![rel])),
        }
        let steps = item.steps.iter().flat_map(|s| s.content.iter().flatten());
        for path in item.content.iter().chain(steps) {
            named.insert(path);
            if !mds.contains(path) {
                out.push(format!("{rel}: content \"{path}\" has no file"));
            }
        }
    }
    out.extend(where_is.iter().filter(|(_, rels)| rels.len() > 1).map(|(id, rels)| format!("id \"{id}\" is in {}", rels.join(" and "))));
    out.extend(mds.iter().filter(|md| !named.contains(md.as_str())).map(|md| format!("{md}: no item names it")));
    out
}

impl Queue {
    /// Every item of every lane and state (queued, parked, later, done), the faults of those it refused, and the orphans
    pub fn read_all(&self) -> All {
        let (mut items, mut refused) = (vec![], vec![]);
        for folder in FOLDERS {
            for (lane, _) in lanes() {
                for name in jsons_in(&self.root.join(format!("{folder}{lane}"))) {
                    let rel = format!("{folder}{lane}/{name}");
                    match read_item(&self.root, &rel) {
                        Ok(item) => items.push((rel, item)),
                        Err(fault) => refused.push(fault.to_string()),
                    }
                }
            }
        }
        let mut mds = vec![];
        mds_under(&self.root, &self.root.join("items"), &mut mds);
        mds.sort();
        let orphans = orphans(&items, &mds);
        All { items, refused, orphans }
    }

    /// A hand-written JSON whose only wrong field is its lane, in a lane folder (<lane>/, parked|later|done/<lane>/): the lane taken
    /// from the folder (2026-11-04: two error items were written with the wrong lane and held the whole queue)
    fn lane_from_folder(&self) {
        for folder in FOLDERS {
            for (lane, _) in lanes() {
                for name in jsons_in(&self.root.join(format!("{folder}{lane}"))) {
                    let rel = format!("{folder}{lane}/{name}");
                    if !read_item(&self.root, &rel).is_err_and(|f| matches!(f, Error::WrongLane { .. })) {
                        continue;
                    }
                    let Some(mut json) = fs::read_to_string(self.root.join(&rel)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
                    json["lane"] = Value::String(lane.to_string());
                    if let Ok(fixed) = check(&json.to_string(), &rel, lane) {
                        let _ = fs::write(self.root.join(&rel), to_json(&fixed));
                    }
                }
            }
        }
    }

    /// A folder under the queue that is no lane (a rename half done): the sweep removes nothing then
    fn has_unknown_folder(&self) -> bool {
        let top = dirs_in(&self.root).into_iter().filter(|n| !n.starts_with('.') && n != "items" && !FOLDERS.contains(&format!("{n}/").as_str()));
        let states = FOLDERS.iter().filter(|f| !f.is_empty()).flat_map(|f| dirs_in(&self.root.join(f)));
        top.chain(states).any(|n| !lanes().any(|(l, _)| l == n))
    }

    /// A committed items/ file no item names (left by a hand edit that dropped its item) git removes; one not yet committed stays. How many
    fn drop_strays(&self) -> usize {
        if self.has_unknown_folder() {
            return 0;
        }
        let found = self.read_all();
        let owned: Vec<String> = found.refused.iter().flat_map(|l| named_by(&self.root, file_of(l))).collect(); // a refused JSON still owns its .md
        let strays: Vec<&str> = found.orphans.iter().filter_map(|l| l.strip_suffix(": no item names it")).filter(|md| md.starts_with("items/") && md.ends_with(".md"))
            .filter(|md| !owned.iter().any(|o| o == md))
            .filter(|md| self.git(&["ls-files", "--error-unmatch", md]).ok())
            .collect();
        if strays.is_empty() || strays.len() > MAX_STRAYS {
            return 0;
        }
        strays.iter().for_each(|md| drop(self.git(&["rm", "-q", "-f", md])));
        strays.len()
    }

    /// The paths of the item files (.json, .md, and an old .item) changed or new in the folder, not yet committed, under the folder
    fn by_hand(&self) -> Vec<String> {
        let out = self.git(&["status", "--porcelain", "-uall"]).stdout;
        out.split('\n').filter(|l| [".item", ".json", ".md"].iter().any(|e| l.ends_with(e))).filter_map(|l| l.get(3..)).map(String::from).collect()
    }

    /// The files written by hand committed as one commit, the stray .md files removed first (their own commit); what does not fit (a
    /// refused file, an orphan, an old .item file) said in queue.log and as one "not queued:" line each, and left out: the good files
    /// written by hand are committed all the same. Then the branch pulled and pushed. The caller holds the lock
    pub fn sync(&self) -> bool {
        let there = self.root.join(".git").exists();
        let gone = if there { self.drop_strays() } else { 0 };
        if gone > 0 {
            return self.save(&format!("queue: {gone} items/ file(s) no item names removed"));
        }
        if there {
            self.lane_from_folder();
        }
        let found = self.read_all();
        let mds: Vec<String> = found.refused.iter().flat_map(|f| named_by(&self.root, file_of(f))).collect(); // a refused JSON's .md is no orphan to say again
        let faults: Vec<&String> = found.refused.iter().chain(found.orphans.iter().filter(|f| !mds.iter().any(|m| m == file_of(f)))).collect();
        for fault in &faults {
            self.say(fault);
            self.not_queued(&format!("queue check: {fault}; left out of the commit"));
        }
        let left: HashSet<&str> = faults.iter().map(|f| file_of(f)).chain(mds.iter().map(String::as_str)).collect();
        let mut names = vec![];
        for path in self.by_hand().into_iter().filter(|p| !left.contains(p.as_str())) {
            if path.ends_with(".item") {
                self.not_queued(&format!("queue check: {path}: an old .item file is no item; add it with queue-add"));
            } else {
                names.push(path);
            }
        }
        if names.is_empty() {
            return self.pull_push();
        }
        let mut add = vec!["add", "--"];
        add.extend(names.iter().map(String::as_str));
        self.git(&add);
        let list = names.iter().map(|p| p.rsplit('/').next().unwrap_or(p)).collect::<Vec<_>>().join(", ");
        self.commit(&format!("queue: added by hand: {list}")) && self.pull_push()
    }
}

use super::files::with_lock;
use crate::cmds::devhome::DevHome;
use crate::error::IoAt;
use crate::queue::pairs::Pairs;
use crate::queue::Queue;
use crate::reader::items::{lanes, Item};
use crate::reader::parts::join_parts;
use crate::Error;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

pub const ARGS: &str = "";
pub const HELP: &str = "one-time migration: move each queue item's text to items/<id>.md, merge multi-file folds with Part <n> markers, remove old text files, strip content from JSON, and commit once on queue.";

struct Entry {
    state: &'static str,
    rel: String,
    item: Item,
    target: String,
    raw_content: Vec<String>,
    has_content: bool,
}

fn state_of(folder: &str) -> &'static str {
    match folder {
        "parked/" => "parked",
        "later/" => "later",
        "done/" => "done",
        _ => "queued",
    }
}

fn collect(q: &Queue) -> Result<Vec<Entry>, Error> {
    let mut entries = vec![];
    for folder in Pairs::FOLDERS {
        let state = state_of(folder);
        for (lane, _) in lanes() {
            let dir = q.pairs.root.join(format!("{folder}{lane}"));
            let mut names: Vec<String> = fs::read_dir(&dir)
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| {
                    Path::new(n).extension().is_some_and(|e| e == "json") && !n.starts_with('.')
                })
                .collect();
            names.sort();
            for name in names {
                let rel = format!("{folder}{lane}/{name}");
                let raw = fs::read_to_string(q.pairs.root.join(&rel)).at(&rel)?;
                let json: Value =
                    serde_json::from_str(&raw).map_err(|e| Error::Unread(format!("{rel}: {e}")))?;
                let raw_content: Vec<String> = json
                    .get("content")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                let step_content = json
                    .get("steps")
                    .and_then(Value::as_array)
                    .is_some_and(|steps| steps.iter().any(|s| s.get("content").is_some()));
                let has_content = json.get("content").is_some() || step_content;
                let item = q.pairs.read(&rel)?;
                let target = Pairs::md_rel(&item.id);
                entries.push(Entry {
                    state,
                    rel,
                    item,
                    target,
                    raw_content,
                    has_content,
                });
            }
        }
    }
    Ok(entries)
}

fn check_collisions(q: &Queue, entries: &[Entry]) -> Result<(), Error> {
    let mut by_target: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut owners: HashMap<&str, Vec<&str>> = HashMap::new();
    for entry in entries {
        by_target.entry(&entry.target).or_default().push(&entry.rel);
        if entry.raw_content.is_empty() {
            if q.pairs.root.join(&entry.target).exists() {
                owners.entry(&entry.target).or_default().push(&entry.rel);
            }
        } else {
            for p in &entry.raw_content {
                owners.entry(p).or_default().push(&entry.rel);
            }
        }
    }
    for entry in entries {
        let same_target = &by_target[entry.target.as_str()];
        if same_target.len() > 1 {
            return Err(Error::Refused(format!(
                "queue-rename-content: {} and {} both map to {}",
                same_target[0], same_target[1], entry.target
            )));
        }
        if let Some(other) = owners
            .get(entry.target.as_str())
            .and_then(|list| list.iter().find(|r| **r != entry.rel.as_str()))
        {
            return Err(Error::Refused(format!(
                "queue-rename-content: {} belongs to {}, cannot write {}",
                entry.target, other, entry.rel
            )));
        }
        if !entry.raw_content.is_empty()
            && !entry.raw_content.contains(&entry.target)
            && q.pairs.root.join(&entry.target).exists()
        {
            return Err(Error::Refused(format!(
                "queue-rename-content: {} already exists for {}",
                entry.target, entry.rel
            )));
        }
    }
    Ok(())
}

pub fn run_on(q: &Queue) -> Result<String, Error> {
    if !q.branch.ensure() {
        return Err(Error::Failed(
            "queue-rename-content: queue folder not available".into(),
        ));
    }
    let lock = DevHome::of(&q.tools).join("state/queue-folder.lock.d");
    with_lock(&lock, || {
        let entries = collect(q)?;
        check_collisions(q, &entries)?;
        let targets: HashSet<&str> = entries.iter().map(|e| e.target.as_str()).collect();
        let mut updates: Vec<(&Entry, Option<String>)> = vec![];
        let mut stale: Vec<&str> = vec![];
        for entry in &entries {
            let needs_text = !entry.raw_content.is_empty()
                && (entry.raw_content.len() > 1 || entry.raw_content[0] != entry.target);
            if !entry.has_content && !needs_text {
                continue;
            }
            let new_md = if needs_text {
                let mut texts = Vec::with_capacity(entry.raw_content.len());
                for p in &entry.raw_content {
                    let body = fs::read_to_string(q.pairs.root.join(p)).at(p)?;
                    texts.push(body);
                    if p != &entry.target && !targets.contains(p.as_str()) {
                        stale.push(p);
                    }
                }
                Some(if texts.len() == 1 {
                    texts.into_iter().next().unwrap_or_default()
                } else {
                    join_parts(&texts)
                })
            } else {
                None
            };
            updates.push((entry, new_md));
        }
        if updates.is_empty() {
            return Ok("queue-rename-content: nothing to change".into());
        }
        let changed = updates.len();
        for (entry, new_md) in updates {
            if let Some(md) = new_md {
                Pairs::write_whole(&q.pairs.root.join(&entry.target), &md)?;
            }
            let mut clean = entry.item.clone();
            clean.legacy_content.clear();
            q.pairs.write(entry.state, &clean)?;
        }
        for path in stale {
            let _ = fs::remove_file(q.pairs.root.join(path));
        }
        if !q.branch.save(&format!(
            "queue: one name and one text file ({changed} items)"
        )) {
            return Err(Error::Failed(
                "queue-rename-content: committed here, not pushed to origin".into(),
            ));
        }
        Ok(format!("queue-rename-content: updated {changed} item(s)"))
    })?
}

pub fn main(tools: &Path, args: &[String]) -> i32 {
    if !args.is_empty() {
        eprintln!("usage: prw-dev run queue-rename-content");
        return 2;
    }
    match run_on(&Queue::at(tools)) {
        Ok(line) => {
            println!("{line}");
            0
        }
        Err(why) => {
            eprintln!("{why}");
            1
        }
    }
}

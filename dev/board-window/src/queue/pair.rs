// An item as a pair of files (the twin of runner/ts/item.mjs): <id>.json in its state's folder under the queue folder
// (<lane>/, parked|later|done/<lane>/) and its words in items/<id>.md. Read through reader::items::check, written whole.
use crate::cmds::files::put_beside;
use crate::reader::items::{check, Item};
use std::fs;
use std::path::Path;

/// The path under the queue folder of the item `id` of `lane` in `state` (queued, parked, later or done)
pub fn rel_of(state: &str, lane: &str, id: &str) -> String {
    if state == "queued" { format!("{lane}/{id}.json") } else { format!("{state}/{lane}/{id}.json") }
}

/// The item at `rel` (its path under `root`), or one line saying why not
pub fn read_item(root: &Path, rel: &str) -> Result<Item, String> {
    let text = fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel}: {e}"))?;
    let lane = rel.rsplit('/').nth(1).unwrap_or("");
    check(&text, rel, lane).map_err(String::from)
}

/// An item as the text of its file: 2 spaces, the fields in order, a last newline (item.ts's toJson)
pub fn to_json(item: &Item) -> String {
    format!("{}\n", serde_json::to_string_pretty(item).expect("an item writes"))
}

/// The item's fault as it would be written to `state`, or none
fn fault_of(state: &str, item: &Item) -> Option<String> {
    check(&to_json(item), &rel_of(state, &item.lane, &item.id), &item.lane).err().map(String::from)
}

/// The state folders before the lane: queued has none
pub const FOLDERS: [&str; 4] = ["", "parked/", "later/", "done/"];

/// `text` in `path`, its folder made, in one step
pub fn write_whole(path: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    Ok(put_beside(path, text)?)
}

/// The item written to the folder of `state`; its path under `root`, or why not (nothing written)
pub fn write_item(root: &Path, state: &str, item: &Item) -> Result<String, String> {
    if let Some(bad) = fault_of(state, item) {
        return Err(bad);
    }
    let rel = rel_of(state, &item.lane, &item.id);
    write_whole(&root.join(&rel), &to_json(item))?;
    Ok(rel)
}

/// The item at `from` moved to the folder of `to`, `change` applied to its copy: the new JSON first, the old one out after (when it
/// cannot go, the new one goes and nothing moved). Its words stay. The new path; also refused when another item is there already
pub fn move_item(root: &Path, from: &str, to: &str, change: impl FnOnce(Item) -> Item) -> Result<String, String> {
    let item = read_item(root, from)?;
    let there = rel_of(to, &item.lane, &item.id);
    if there != from && root.join(&there).exists() {
        return Err(format!("{there}: already there"));
    }
    let wrote = write_item(root, to, &change(item))?;
    if wrote == from {
        return Ok(wrote);
    }
    if let Err(e) = fs::remove_file(root.join(from)) {
        let _ = fs::remove_file(root.join(&wrote)); // the old one stays: nothing half-moved
        return Err(format!("{from}: not moved: {e}"));
    }
    Ok(wrote)
}

/// The files of the pair at `rel`: its JSON and every .md it names (its steps' too)
pub fn files_of(rel: &str, item: &Item) -> Vec<String> {
    let steps = item.steps.iter().flat_map(|s| s.content.iter().flatten().cloned());
    std::iter::once(rel.to_string()).chain(item.content.iter().cloned()).chain(steps).collect()
}

/// The JSON at `rel` and every .md it names deleted
pub fn delete_pair(root: &Path, rel: &str) {
    let files = read_item(root, rel).map_or_else(|_| vec![rel.to_string()], |item| files_of(rel, &item));
    for file in files {
        let _ = fs::remove_file(root.join(file));
    }
}

/// The items (<id>.json) in the folder `dir` under `root`, by file name; a file that does not read is left out
pub fn pairs_in(root: &Path, dir: &str) -> Vec<Item> {
    let mut names: Vec<String> = fs::read_dir(root.join(dir))
        .map(|entries| entries.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect())
        .unwrap_or_default();
    names.retain(|n| n.ends_with(".json") && !n.starts_with('.'));
    names.sort();
    names.iter().filter_map(|n| read_item(root, &if dir.is_empty() { n.clone() } else { format!("{dir}/{n}") }).ok()).collect()
}

/// The words of an item (its first .md); "" when the file is missing
pub fn md_of(root: &Path, item: &Item) -> String {
    item.content.first().and_then(|p| fs::read_to_string(root.join(p)).ok()).unwrap_or_default()
}

/// The item and its words `md` written (the .md first, at the item's first path); its path under `root`, or why not (nothing written)
pub fn write_pair(root: &Path, state: &str, item: &Item, md: &str) -> Result<String, String> {
    if let Some(bad) = fault_of(state, item) {
        return Err(bad);
    }
    write_whole(&root.join(&item.content[0]), md)?;
    write_item(root, state, item)
}

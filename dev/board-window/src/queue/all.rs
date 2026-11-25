// Every item of the queue folder, read at once: what `Pairs::all` gives and `Queue::sync` and the stray sweep look at.
use crate::reader::items::Item;
use std::collections::HashSet;

/// Every item of every lane and state, with its path under the queue folder; the faults of those it refused; the orphans
pub struct All {
    pub items: Vec<(String, Item)>,
    pub refused: Vec<String>,
    pub orphans: Vec<String>,
}

impl All {
    /// The file a fault line names: its first word before ": "; "" when it names none
    pub fn file_of(fault: &str) -> &str {
        fault
            .split_once(": ")
            .map(|(file, _)| file)
            .filter(|f| !f.is_empty() && !f.contains(char::is_whitespace))
            .unwrap_or("")
    }

    /// The lines of what does not fit: a content path with no .md, an id in two folders, an .md under items/ no item names
    pub fn orphans(found: &[(String, Item)], mds: &[String]) -> Vec<String> {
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
        out.extend(
            where_is
                .iter()
                .filter(|(_, rels)| rels.len() > 1)
                .map(|(id, rels)| format!("id \"{id}\" is in {}", rels.join(" and "))),
        );
        out.extend(
            mds.iter()
                .filter(|md| !named.contains(md.as_str()))
                .map(|md| format!("{md}: no item names it")),
        );
        out
    }
}

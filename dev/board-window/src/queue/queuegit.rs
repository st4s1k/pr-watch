use super::all::All;
use super::branch::Branch;
use super::history::History;
use super::pairs::Pairs;
use crate::cmds::devhome::DevHome;
use crate::cmds::files;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const MAX_STRAYS: usize = 5;

#[derive(Clone)]
pub struct QueueGit {
    pub(crate) tools: PathBuf,
    pub(crate) branch: Branch,
    pub(crate) pairs: Pairs,
}

impl QueueGit {
    pub fn save_locked(&self, message: &str) -> bool {
        let lock = DevHome::of(&self.tools).join("state/queue-folder.lock.d");
        files::with_lock(&lock, || self.branch.save(message)).unwrap_or(false)
    }

    pub(crate) fn drop_strays(&self) -> usize {
        if self.pairs.has_unknown_folder() {
            return 0;
        }
        let found = self.pairs.all();
        let owned: Vec<String> = found
            .refused
            .iter()
            .flat_map(|l| self.pairs.named_by(All::file_of(l)))
            .collect();
        let strays: Vec<&str> = found
            .orphans
            .iter()
            .filter_map(|l| l.strip_suffix(": no item names it"))
            .filter(|md| {
                md.starts_with("items/") && Path::new(md).extension().is_some_and(|e| e == "md")
            })
            .filter(|md| !owned.iter().any(|o| o == md))
            .filter(|md| self.branch.git(&["ls-files", "--error-unmatch", md]).ok())
            .collect();
        if strays.is_empty() || strays.len() > MAX_STRAYS {
            return 0;
        }
        for md in &strays {
            drop(self.branch.git(&["rm", "-q", "-f", md]));
        }
        strays.len()
    }

    pub fn sync(&self, history: &History) -> bool {
        let there = self.pairs.root.join(".git").exists();
        let gone = if there { self.drop_strays() } else { 0 };
        if gone > 0 {
            return self.branch.save(&format!(
                "queue: {gone} items/ file(s) no item names removed"
            ));
        }
        if there {
            self.pairs.fix_lanes();
        }
        let found = self.pairs.all();
        let mds: Vec<String> = found
            .refused
            .iter()
            .flat_map(|f| self.pairs.named_by(All::file_of(f)))
            .collect();
        let faults: Vec<&String> = found
            .refused
            .iter()
            .chain(
                found
                    .orphans
                    .iter()
                    .filter(|f| !mds.iter().any(|m| m == All::file_of(f))),
            )
            .collect();
        for fault in &faults {
            history.say(fault);
            history.not_queued(&format!("queue check: {fault}; left out of the commit"));
        }
        let left: HashSet<&str> = faults
            .iter()
            .map(|f| All::file_of(f))
            .chain(mds.iter().map(String::as_str))
            .collect();
        let mut names = vec![];
        for path in self
            .branch
            .by_hand()
            .into_iter()
            .filter(|p| !left.contains(p.as_str()))
        {
            if Path::new(&path).extension().is_some_and(|e| e == "item") {
                history.not_queued(&format!(
                    "queue check: {path}: an old .item file is no item; add it with queue-add"
                ));
            } else {
                names.push(path);
            }
        }
        if names.is_empty() {
            return self.branch.pull_push();
        }
        let mut add = vec!["add", "--"];
        add.extend(names.iter().map(String::as_str));
        self.branch.git(&add);
        let list = names
            .iter()
            .map(|p| p.rsplit('/').next().unwrap_or(p))
            .collect::<Vec<_>>()
            .join(", ");
        self.branch.commit(&format!("queue: added by hand: {list}")) && self.branch.pull_push()
    }
}
